//! Round 28 (lane folders, Sam's 105: "would let agents make the folders too right and edit them around?"): Lumen's
//! `folders` tool, with which an agent or a bot organises her threads into folders, as she does in the Inbox and
//! Threads: list them; make one (with threads in it, where it sits); rename it; change its icon or picture; move it in
//! the list; put threads in and take them out; delete one. A folder deleted never deletes a thread: its threads go back
//! to the list. The folders are her settings' (`threadFolders`, lumen-proto `thread_folders.rs`) and a folder's place
//! is her order of each place (`listOrders`), so every change goes through `settings.set` and reaches every device as
//! her own changes do. `list` at any level; every other action from Auto-edit (Plan changes nothing).

use std::{path::Path, sync::Arc};

use lumen_proto::*;
use serde_json::Value;

use crate::{
    engine::Engine,
    tools::{Caller, Fail, arg, local_thread, need},
};

/// The tool's words (`tools/mod.rs`, "folders").
pub const ABOUT: &str = "Organises the person's threads into folders, as they do in the Inbox and Threads; use it when they ask. A folder holds threads from any project or agent; a thread is in one folder at most. Actions: list (every folder with its threads); create (name, else the theme's name for a new folder; optional icon, picture, threads, and where it sits: before or after a thread or folder, or to top or bottom); rename (folder, name); icon (folder, and icon: one of Lumen's icon names such as folder, folder-open, star, bookmark, tag, zap, globe, layers, book-open, terminal, bot, shield, image, \"\" for the theme's; or picture: a data:image address or an image file inside your project of at most 36 KB, \"\" for none); move (folder, before or after a thread or folder id, or to top or bottom; place inbox or threads, else both); put (folder, threads: thread ids; taken out of any other folder); take (threads: back to the list); delete (folder: the folder goes, its threads go back to the list and are never deleted). A folder is named by its id or its name. Deleting threads is never done here. Plan may list only.";

/// The tool's arguments, as JSON Schema `properties`.
pub fn props() -> Value {
    serde_json::json!({
        "action": {"type": "string", "enum": ["list", "create", "rename", "icon", "move", "put", "take", "delete"]},
        "folder": {"type": "string", "description": "The folder's id or name."},
        "name": {"type": "string"},
        "icon": {"type": "string", "description": "An icon name of Lumen's; \"\" for the theme's."},
        "picture": {"type": "string", "description": "A data:image address, or an image file inside your project; \"\" for none."},
        "threads": {"type": "array", "items": {"type": "string"}, "description": "Thread ids."},
        "before": {"type": "string", "description": "A thread or folder id it goes before."},
        "after": {"type": "string", "description": "A thread or folder id it goes after."},
        "to": {"type": "string", "enum": ["top", "bottom"]},
        "place": {"type": "string", "enum": ["inbox", "threads"], "description": "Only this list; else both."}
    })
}

/// Where a folder goes in her order of a place.
#[derive(Debug, Clone, PartialEq)]
pub enum Spot {
    Top,
    Bottom,
    Before(String),
    After(String),
}

/// Her order of a place with `entry` put at `spot`. A folder with no entry sits at the top, so `Top` takes its entry
/// out. Before or after one not in her order yet: that one goes first, with the entry beside it.
pub fn place_entry(order: &mut Vec<Id>, entry: &str, spot: &Spot) {
    order.retain(|x| x != entry);
    match spot {
        Spot::Top => {}
        Spot::Bottom => order.push(entry.to_string()),
        Spot::Before(x) | Spot::After(x) => {
            let at = match order.iter().position(|y| y == x) {
                Some(i) => i,
                None => {
                    order.insert(0, x.clone());
                    0
                }
            };
            let at = if matches!(spot, Spot::After(_)) { at + 1 } else { at };
            order.insert(at, entry.to_string());
        }
    }
    order.truncate(LIST_ORDER_MAX);
}

/// The folder named by `r`: its id, else its name (any case).
pub fn find_folder<'a>(fs: &'a [ThreadFolder], r: &str) -> Option<&'a ThreadFolder> {
    let r = r.trim();
    fs.iter().find(|f| f.id == r).or_else(|| fs.iter().find(|f| f.name.to_lowercase() == r.to_lowercase()))
}

/// A new folder's id, unused.
fn new_id(fs: &[ThreadFolder]) -> String {
    loop {
        let id = format!("f{}", crate::util::random_chars(10).to_lowercase());
        if !fs.iter().any(|f| f.id == id) {
            return id;
        }
    }
}

/// Every thread taken out of every folder, then `ids` put into `into` (at its end).
pub fn put_threads(fs: &mut [ThreadFolder], into: Option<&str>, ids: &[Id]) {
    for f in fs.iter_mut() {
        f.threads.retain(|t| !ids.contains(t));
    }
    if let Some(f) = into.and_then(|id| fs.iter_mut().find(|f| f.id == id)) {
        f.threads.extend(ids.iter().cloned());
    }
}

/// An image file's bytes as a `data:` address, by what its first bytes say it is.
fn picture_of(bytes: &[u8]) -> Option<String> {
    let kind = if bytes.starts_with(b"\x89PNG\r\n\x1a\n") {
        "png"
    } else if bytes.starts_with(&[0xff, 0xd8, 0xff]) {
        "jpeg"
    } else if bytes.starts_with(b"GIF8") {
        "gif"
    } else if bytes.len() > 12 && &bytes[0..4] == b"RIFF" && &bytes[8..12] == b"WEBP" {
        "webp"
    } else {
        return None;
    };
    Some(format!("data:image/{kind};base64,{}", crate::util::b64_encode(bytes)))
}

fn bad(why: impl Into<String>) -> Fail {
    Fail::Refused(ToolRefusal::Bad, format!("{} Nothing was done.", why.into()))
}

impl Engine {
    pub(crate) async fn tool_folders(self: &Arc<Self>, caller: &Caller, args: &Value) -> Result<String, Fail> {
        let action = arg(args, "action").unwrap_or_default();
        match action.as_str() {
            "list" => Ok(self.folders_words()),
            "create" | "rename" | "icon" | "move" | "put" | "take" | "delete" => {
                need(caller.level, Access::AcceptEdits, "changing the person's folders")?;
                self.folders_change(caller, &action, args).await
            }
            "" => Err(bad("The call needs an action: list, create, rename, icon, move, put, take or delete.")),
            other => Err(bad(format!("{other} is not an action; use list, create, rename, icon, move, put, take or delete."))),
        }
    }

    /// Every folder, its id, icon and threads (each with its title), in words.
    fn folders_words(&self) -> String {
        let st = self.lock();
        let fs = &st.settings.thread_folders;
        if fs.is_empty() {
            return "The person has no folders yet. Make one with action create.".into();
        }
        let mut out = format!("The person's folders ({}):", fs.len());
        for f in fs {
            let look = match (&f.picture, &f.icon) {
                (Some(_), _) => "her own picture".to_string(),
                (None, Some(i)) => format!("icon {i}"),
                (None, None) => "the theme's icon".to_string(),
            };
            out.push_str(&format!("\n- {} (id {}, {look}), {} threads", f.name, f.id, f.threads.len()));
            for t in &f.threads {
                let title = st.threads.get(t).map(|r| r.rec.shell.title.trim().to_string());
                match title {
                    Some(x) if !x.is_empty() => out.push_str(&format!("\n  - {x} (id {t})")),
                    Some(_) => out.push_str(&format!("\n  - untitled (id {t})")),
                    None => out.push_str(&format!("\n  - a thread on another computer (id {t})")),
                }
            }
        }
        out
    }

    /// The threads named, each a thread of hers on this computer.
    fn folder_threads(&self, args: &Value) -> Result<Vec<Id>, Fail> {
        let Some(list) = args.get("threads").and_then(Value::as_array) else { return Ok(vec![]) };
        let st = self.lock();
        let mut out = vec![];
        for t in list {
            let Some(t) = t.as_str().map(str::trim).filter(|t| !t.is_empty()) else {
                return Err(bad("threads must be thread ids, as text."));
            };
            local_thread(&st, t).map_err(|_| bad(format!("There is no thread {t} here.")))?;
            if !out.iter().any(|x| x == t) {
                out.push(t.to_string());
            }
        }
        Ok(out)
    }

    /// Where it goes: before or after an id (a folder's name or id, or a thread's id), or to the top or bottom.
    fn folder_spot(fs: &[ThreadFolder], args: &Value) -> Result<Option<Spot>, Fail> {
        let near = |r: String| find_folder(fs, &r).map(|f| folder_order_id(&f.id)).unwrap_or(r);
        if let Some(b) = arg(args, "before") {
            return Ok(Some(Spot::Before(near(b))));
        }
        if let Some(a) = arg(args, "after") {
            return Ok(Some(Spot::After(near(a))));
        }
        match arg(args, "to").as_deref() {
            Some("top") => Ok(Some(Spot::Top)),
            Some("bottom") => Ok(Some(Spot::Bottom)),
            Some(x) => Err(bad(format!("to is top or bottom, not {x}."))),
            None => Ok(None),
        }
    }

    /// A picture as given: `""` none, a `data:` address, or an image file inside the caller's project.
    async fn folder_picture(&self, caller: &Caller, p: &str) -> Result<Option<String>, Fail> {
        if p.is_empty() {
            return Ok(None);
        }
        if p.starts_with("data:") {
            return if folder_picture_ok(p) {
                Ok(Some(p.to_string()))
            } else {
                Err(bad(format!(
                    "picture must be a PNG, JPEG, WebP or GIF as a data: address of at most {} KB.",
                    FOLDER_PICTURE_MAX / 1024
                )))
            };
        }
        let root = std::fs::canonicalize(&caller.cwd).map_err(|_| bad("Your project's folder can't be read."))?;
        let path = std::fs::canonicalize(root.join(Path::new(p))).map_err(|_| bad(format!("There is no file {p}.")))?;
        if !path.starts_with(&root) {
            return Err(bad("A picture file must be inside your project's folder."));
        }
        let bytes = tokio::fs::read(&path).await.map_err(|_| bad(format!("{p} can't be read.")))?;
        picture_of(&bytes).filter(|d| folder_picture_ok(d)).map(Some).ok_or_else(|| {
            bad(format!("{p} must be a PNG, JPEG, WebP or GIF of at most {} KB.", FOLDER_PICTURE_MAX * 3 / 4 / 1024))
        })
    }

    async fn folders_change(self: &Arc<Self>, caller: &Caller, action: &str, args: &Value) -> Result<String, Fail> {
        let (mut fs, mut orders, theme_name) = {
            let st = self.lock();
            let name = st.theme_newest(&st.theme_default()).and_then(|k| k.theme.folders).and_then(|f| f.name);
            (st.settings.thread_folders.clone(), st.settings.list_orders.clone(), name)
        };
        let pick = |fs: &[ThreadFolder]| -> Result<String, Fail> {
            let r = arg(args, "folder").ok_or_else(|| bad("Name the folder (folder: its id or name)."))?;
            find_folder(fs, &r).map(|f| f.id.clone()).ok_or_else(|| bad(format!("There is no folder {r}; list shows them.")))
        };
        let places = |orders: &mut ListOrders, entry: &str, spot: &Spot| match arg(args, "place").as_deref() {
            Some("inbox") => place_entry(&mut orders.inbox, entry, spot),
            Some("threads") => place_entry(&mut orders.threads, entry, spot),
            _ => {
                place_entry(&mut orders.inbox, entry, spot);
                place_entry(&mut orders.threads, entry, spot);
            }
        };
        let words = match action {
            "create" => {
                let name = arg(args, "name").or(theme_name).unwrap_or_else(|| "New folder".into());
                let name = folder_name(&name).ok_or_else(|| bad(format!("A name is 1 to {FOLDER_NAME_MAX} characters on one line.")))?;
                let id = new_id(&fs);
                let icon = arg(args, "icon");
                let picture = match args.get("picture").and_then(Value::as_str) {
                    Some(p) => self.folder_picture(caller, p.trim()).await?,
                    None => None,
                };
                let threads = self.folder_threads(args)?;
                fs.push(ThreadFolder { id: id.clone(), name: name.clone(), icon, picture, threads: vec![] });
                put_threads(&mut fs, Some(&id), &threads);
                if let Some(spot) = Self::folder_spot(&fs, args)? {
                    places(&mut orders, &folder_order_id(&id), &spot);
                }
                format!("Made the folder {name} (id {id}) with {} threads.", threads.len())
            }
            "rename" => {
                let id = pick(&fs)?;
                let name = arg(args, "name").and_then(|n| folder_name(&n)).ok_or_else(|| {
                    bad(format!("A new name is 1 to {FOLDER_NAME_MAX} characters on one line."))
                })?;
                let f = fs.iter_mut().find(|f| f.id == id).expect("picked");
                let was = std::mem::replace(&mut f.name, name.clone());
                format!("Renamed the folder {was} to {name}.")
            }
            "icon" => {
                let id = pick(&fs)?;
                let picture = match args.get("picture").and_then(Value::as_str) {
                    Some(p) => Some(self.folder_picture(caller, p.trim()).await?),
                    None => None,
                };
                let icon = args.get("icon").and_then(Value::as_str).map(|i| i.trim().to_string());
                if icon.is_none() && picture.is_none() {
                    return Err(bad("Give icon (an icon name, \"\" for the theme's) or picture (\"\" for none)."));
                }
                let f = fs.iter_mut().find(|f| f.id == id).expect("picked");
                if let Some(i) = icon {
                    f.icon = (!i.is_empty()).then_some(i);
                }
                if let Some(p) = picture {
                    f.picture = p;
                }
                let now = match (&f.picture, &f.icon) {
                    (Some(_), _) => "a picture".to_string(),
                    (None, Some(i)) => format!("the icon {i}"),
                    (None, None) => "the theme's icon".to_string(),
                };
                format!("The folder {} now wears {now}.", f.name)
            }
            "move" => {
                let id = pick(&fs)?;
                let spot = Self::folder_spot(&fs, args)?.ok_or_else(|| bad("Say where: before, after, or to top or bottom."))?;
                places(&mut orders, &folder_order_id(&id), &spot);
                let name = &fs.iter().find(|f| f.id == id).expect("picked").name;
                format!("Moved the folder {name}.")
            }
            "put" => {
                let id = pick(&fs)?;
                let threads = self.folder_threads(args)?;
                if threads.is_empty() {
                    return Err(bad("Give threads: the ids of the threads to put in."));
                }
                put_threads(&mut fs, Some(&id), &threads);
                let name = &fs.iter().find(|f| f.id == id).expect("picked").name;
                format!("Put {} threads in the folder {name}.", threads.len())
            }
            "take" => {
                let threads: Vec<Id> = match args.get("threads").and_then(Value::as_array) {
                    Some(l) => l.iter().filter_map(Value::as_str).map(|s| s.trim().to_string()).filter(|s| !s.is_empty()).collect(),
                    None => vec![],
                };
                if threads.is_empty() {
                    return Err(bad("Give threads: the ids of the threads to take out of their folders."));
                }
                put_threads(&mut fs, None, &threads);
                format!("Took {} threads out of their folders; they are back in the list.", threads.len())
            }
            "delete" => {
                let id = pick(&fs)?;
                let at = fs.iter().position(|f| f.id == id).expect("picked");
                let f = fs.remove(at);
                format!(
                    "Deleted the folder {}. Its {} threads are back in the list; no thread was deleted.",
                    f.name,
                    f.threads.len()
                )
            }
            _ => unreachable!("judged above"),
        };
        let p = SettingsSetParams { thread_folders: Some(fs), list_orders: Some(orders), ..Default::default() };
        self.settings_set(false, p).map_err(|e| bad(e.message))?;
        Ok(words)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn ids(v: &[&str]) -> Vec<Id> {
        v.iter().map(|s| s.to_string()).collect()
    }

    #[test]
    fn a_folder_s_entry_goes_where_it_is_asked() {
        let mut o = ids(&["t1", "t2", "folder_a"]);
        place_entry(&mut o, "folder_a", &Spot::Before("t2".into()));
        assert_eq!(o, ids(&["t1", "folder_a", "t2"]));
        place_entry(&mut o, "folder_a", &Spot::After("t2".into()));
        assert_eq!(o, ids(&["t1", "t2", "folder_a"]));
        place_entry(&mut o, "folder_a", &Spot::Top);
        assert_eq!(o, ids(&["t1", "t2"]), "no entry: the top");
        place_entry(&mut o, "folder_a", &Spot::Bottom);
        assert_eq!(o, ids(&["t1", "t2", "folder_a"]));
        place_entry(&mut o, "folder_a", &Spot::Before("t9".into()));
        assert_eq!(o, ids(&["folder_a", "t9", "t1", "t2"]), "one not placed yet goes first, the folder beside it");
    }

    #[test]
    fn a_thread_is_in_one_folder_and_taking_it_out_keeps_it() {
        let f = |id: &str, t: &[&str]| ThreadFolder { id: id.into(), name: id.into(), icon: None, picture: None, threads: ids(t) };
        let mut fs = vec![f("a", &["t1", "t2"]), f("b", &["t3"])];
        put_threads(&mut fs, Some("b"), &ids(&["t1"]));
        assert_eq!((fs[0].threads.clone(), fs[1].threads.clone()), (ids(&["t2"]), ids(&["t3", "t1"])));
        put_threads(&mut fs, None, &ids(&["t3"]));
        assert_eq!(fs[1].threads, ids(&["t1"]));
        assert_eq!(find_folder(&fs, "A").map(|f| f.id.as_str()), Some("a"), "by its name, any case");
    }

    #[test]
    fn a_picture_file_is_known_by_its_first_bytes() {
        assert!(picture_of(b"\x89PNG\r\n\x1a\nrest").unwrap().starts_with("data:image/png;base64,"));
        assert!(picture_of(b"GIF89a....").unwrap().starts_with("data:image/gif;base64,"));
        assert!(picture_of(b"<svg></svg>").is_none());
    }
}
