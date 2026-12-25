//! Round 28 (lane folders, Sam's 105: "draw thread folders in inbox/threads view"): her own folders of threads, across
//! projects and agents, kept with her settings (`Settings.threadFolders`), so they survive a restart and every device
//! connected to the computer has the same folders, as it has the rest of her settings. `settings.set` with
//! `threadFolders` replaces the whole list. Where a folder sits in the Inbox and in Threads is her own order of each
//! place (`listOrders`, `list_order.rs`): the folder's place there is the entry `folder_<id>`; a folder not in a
//! place's order sits at its top.
//!
//! ```text
//! threadFolders?: [{ id: "<1 to 40 of a-z 0-9 - _>", name: "<1 to 60 plain characters>",
//!                    icon?: "<an icon of Lumen's tables>", picture?: "data:image/png;base64,…",
//!                    threads: ["<thread id>", …] }]
//! ```
//!
//! A folder holds threads in her order. A thread is in one folder at most (given in two, it is kept in the first). A
//! thread another computer of hers has may be in one, so the ids are not checked against this computer's threads. A
//! folder deleted never deletes a thread: its threads go back to the list. With no icon and no picture a folder
//! wears the theme's (`ThemeFolders`, below), else Lumen's folder.
//!
//! A theme may give folders their defaults (`Theme.folders`): the icon and the picture a folder wears when it has
//! none of its own, and the name a new folder starts with.

use serde::{Deserialize, Serialize};

use crate::Id;

/// The `features` name of an engine that keeps `threadFolders` in the settings.
pub const FEATURE_THREAD_FOLDERS: &str = "thread-folders";
/// At most this many folders.
pub const FOLDERS_MAX: usize = 200;
/// The length of a folder's id, in characters.
pub const FOLDER_ID_MAX: usize = 40;
/// The length of a folder's name, in characters.
pub const FOLDER_NAME_MAX: usize = 60;
/// The largest picture a folder (or a theme's folder) may wear, as its `data:` address, in bytes.
pub const FOLDER_PICTURE_MAX: usize = 48 * 1024;
/// All the folders' pictures together, in bytes.
pub const FOLDER_PICTURES_MAX: usize = 768 * 1024;
/// A folder's entry in her order of a place (`listOrders`): this, then its id.
pub const FOLDER_ORDER_PREFIX: &str = "folder_";

/// One of her folders.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "specta", derive(specta::Type))]
#[serde(rename_all = "camelCase")]
pub struct ThreadFolder {
    pub id: String,
    pub name: String,
    /// An icon of Lumen's tables (`app/tools/pixel-icons.json`); absent: the theme's, else Lumen's folder.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub icon: Option<String>,
    /// Her own picture, a small `data:image/…;base64,` address; it wins over the icon.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub picture: Option<String>,
    /// Its threads, in her order.
    #[serde(default)]
    pub threads: Vec<Id>,
}

/// A theme's defaults for folders.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "specta", derive(specta::Type))]
#[serde(rename_all = "camelCase")]
pub struct ThemeFolders {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub icon: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub picture: Option<String>,
    /// The name a new folder starts with.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub name: Option<String>,
}

/// A folder's entry in her order of a place.
pub fn folder_order_id(id: &str) -> String {
    format!("{FOLDER_ORDER_PREFIX}{id}")
}

/// A folder's id: 1 to [`FOLDER_ID_MAX`] of `a-z 0-9 - _`.
pub fn folder_id_ok(id: &str) -> bool {
    !id.is_empty()
        && id.len() <= FOLDER_ID_MAX
        && id.bytes().all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == b'-' || c == b'_')
}

/// A name of one line, 1 to [`FOLDER_NAME_MAX`] characters, trimmed; `None` where it can't be one.
pub fn folder_name(n: &str) -> Option<String> {
    let t = n.trim();
    (!t.is_empty() && t.chars().count() <= FOLDER_NAME_MAX && !t.chars().any(char::is_control)).then(|| t.to_string())
}

/// An icon of Lumen's tables.
pub fn folder_icon_ok(n: &str) -> bool {
    crate::theme::app_icon_names().iter().any(|x| x == n)
}

/// A small picture as a `data:` address: PNG, JPEG, WebP or GIF, in base64, at most [`FOLDER_PICTURE_MAX`] bytes.
pub fn folder_picture_ok(p: &str) -> bool {
    let Some(rest) = ["data:image/png;base64,", "data:image/jpeg;base64,", "data:image/webp;base64,", "data:image/gif;base64,"]
        .iter()
        .find_map(|h| p.strip_prefix(h))
    else {
        return false;
    };
    p.len() <= FOLDER_PICTURE_MAX
        && !rest.is_empty()
        && rest.bytes().all(|c| c.is_ascii_alphanumeric() || c == b'+' || c == b'/' || c == b'=')
}

/// Her folders as given, each checked, every thread in one folder at most (its first), `""` icons and pictures left
/// out; the first problem, in words an agent can act on, where one can't be kept.
pub fn tidy_folders(v: Vec<ThreadFolder>) -> Result<Vec<ThreadFolder>, String> {
    if v.len() > FOLDERS_MAX {
        return Err(format!("threadFolders: at most {FOLDERS_MAX} folders"));
    }
    let mut out: Vec<ThreadFolder> = Vec::with_capacity(v.len());
    let mut seen = std::collections::HashSet::new();
    let mut pictures = 0usize;
    for f in v {
        let id = f.id.trim().to_string();
        if !folder_id_ok(&id) {
            return Err(format!("threadFolders: a folder's id is 1 to {FOLDER_ID_MAX} of a-z, 0-9, - and _ (\"{id}\")"));
        }
        if out.iter().any(|x| x.id == id) {
            return Err(format!("threadFolders: two folders have the id {id}"));
        }
        let Some(name) = folder_name(&f.name) else {
            return Err(format!("threadFolders: a folder's name is 1 to {FOLDER_NAME_MAX} characters on one line ({id})"));
        };
        let icon = f.icon.map(|i| i.trim().to_string()).filter(|i| !i.is_empty());
        if let Some(i) = &icon {
            if !folder_icon_ok(i) {
                return Err(format!("threadFolders: {i} is not an icon of Lumen's tables ({id})"));
            }
        }
        let picture = f.picture.filter(|p| !p.is_empty());
        if let Some(p) = &picture {
            if !folder_picture_ok(p) {
                return Err(format!(
                    "threadFolders: a picture is a PNG, JPEG, WebP or GIF as a data: address of at most {} KB ({id})",
                    FOLDER_PICTURE_MAX / 1024
                ));
            }
            pictures += p.len();
        }
        let mut threads: Vec<Id> = vec![];
        for t in f.threads {
            let t = t.trim();
            if t.is_empty() || t.chars().count() > crate::LIST_ORDER_ID_MAX || t.chars().any(char::is_control) {
                return Err(format!(
                    "threadFolders: a thread id is 1 to {} characters on one line ({id})",
                    crate::LIST_ORDER_ID_MAX
                ));
            }
            if seen.insert(t.to_string()) {
                threads.push(t.to_string());
            }
        }
        if threads.len() > crate::LIST_ORDER_MAX {
            return Err(format!("threadFolders: at most {} threads in a folder ({id})", crate::LIST_ORDER_MAX));
        }
        out.push(ThreadFolder { id, name, icon, picture, threads });
    }
    if pictures > FOLDER_PICTURES_MAX {
        return Err(format!("threadFolders: the pictures together are at most {} KB", FOLDER_PICTURES_MAX / 1024));
    }
    Ok(out)
}

/// Her order of a place with the entries of folders she no longer has taken out.
pub fn orders_without_gone_folders(o: &mut crate::ListOrders, folders: &[ThreadFolder]) {
    let keep = |x: &Id| x.strip_prefix(FOLDER_ORDER_PREFIX).is_none_or(|id| folders.iter().any(|f| f.id == id));
    o.inbox.retain(keep);
    o.threads.retain(keep);
}

/// The problems of a theme's `folders`, each naming its field (`theme.rs` `check`; the app's `folders/theme-folders.ts`).
pub fn check_theme_folders(f: Option<&ThemeFolders>) -> Vec<String> {
    let Some(f) = f else { return vec![] };
    let mut out = vec![];
    if let Some(i) = &f.icon {
        if !folder_icon_ok(i) {
            out.push(format!("folders.icon \"{i}\" is not an icon of Lumen's tables (folder, folder-open, star, bookmark…)."));
        }
    }
    if let Some(p) = &f.picture {
        if !folder_picture_ok(p) {
            out.push(format!(
                "folders.picture must be a PNG, JPEG, WebP or GIF as a data: address of at most {} KB.",
                FOLDER_PICTURE_MAX / 1024
            ));
        }
    }
    if let Some(n) = &f.name {
        if folder_name(n).is_none() {
            out.push(format!("folders.name must be 1 to {FOLDER_NAME_MAX} characters on one line."));
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    fn f(id: &str, name: &str, threads: &[&str]) -> ThreadFolder {
        ThreadFolder {
            id: id.into(),
            name: name.into(),
            icon: None,
            picture: None,
            threads: threads.iter().map(|s| s.to_string()).collect(),
        }
    }

    #[test]
    fn folders_are_checked_and_a_thread_is_in_one_at_most() {
        let t = tidy_folders(vec![f("a", " Launch ", &["t1", " t2", "t1"]), f("b", "Nightly", &["t2", "t3"])]).unwrap();
        assert_eq!(t[0].name, "Launch");
        assert_eq!(t[0].threads, vec!["t1".to_string(), "t2".to_string()]);
        assert_eq!(t[1].threads, vec!["t3".to_string()], "t2 stays in its first folder");
        assert!(tidy_folders(vec![f("A b", "x", &[])]).is_err());
        assert!(tidy_folders(vec![f("a", "", &[])]).is_err());
        assert!(tidy_folders(vec![f("a", "x", &[]), f("a", "y", &[])]).is_err());
        assert!(tidy_folders(vec![f("a", "two\nlines", &[])]).is_err());
        let mut bad_icon = f("a", "x", &[]);
        bad_icon.icon = Some("not-an-icon".into());
        assert!(tidy_folders(vec![bad_icon]).is_err());
        let mut ok = f("a", "x", &[]);
        ok.icon = Some("star".into());
        ok.picture = Some("data:image/png;base64,iVBORw0KGgo=".into());
        assert!(tidy_folders(vec![ok]).is_ok());
        let mut bad_pic = f("a", "x", &[]);
        bad_pic.picture = Some("https://example.com/a.png".into());
        assert!(tidy_folders(vec![bad_pic]).is_err());
        let mut empty = f("a", "x", &[]);
        empty.icon = Some(String::new());
        empty.picture = Some(String::new());
        let t = tidy_folders(vec![empty]).unwrap();
        assert_eq!((t[0].icon.as_ref(), t[0].picture.as_ref()), (None, None));
    }

    #[test]
    fn a_gone_folder_leaves_her_order() {
        let mut o = crate::ListOrders {
            inbox: vec!["t1".into(), "folder_a".into(), "folder_gone".into()],
            threads: vec!["folder_gone".into(), "t2".into()],
        };
        orders_without_gone_folders(&mut o, &[f("a", "x", &[])]);
        assert_eq!(o.inbox, vec!["t1".to_string(), "folder_a".to_string()]);
        assert_eq!(o.threads, vec!["t2".to_string()]);
    }

    #[test]
    fn a_theme_s_folder_defaults_are_checked() {
        assert!(check_theme_folders(None).is_empty());
        let ok = ThemeFolders { icon: Some("star".into()), picture: None, name: Some("Box".into()) };
        assert!(check_theme_folders(Some(&ok)).is_empty());
        let bad = ThemeFolders { icon: Some("nope".into()), picture: Some("x".into()), name: Some(" ".into()) };
        let p = check_theme_folders(Some(&bad));
        assert_eq!(p.len(), 3, "{p:?}");
        assert!(p[0].starts_with("folders.icon") && p[1].starts_with("folders.picture") && p[2].starts_with("folders.name"));
    }

    #[test]
    fn none_are_left_out_and_read_back() {
        let v: Vec<ThreadFolder> = serde_json::from_str(r#"[{"id":"a","name":"Launch"}]"#).unwrap();
        assert!(v[0].threads.is_empty());
        assert_eq!(serde_json::to_string(&v[0]).unwrap(), r#"{"id":"a","name":"Launch","threads":[]}"#);
    }
}
