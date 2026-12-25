//! ADDONS.md §9, lane gallery: the examples Lumen ships, offered in Settings → Add-ons → Examples and installed with
//! origin `mine`. Each is a real bundle (§2–§6) in `crates/lumen-engine/addons/examples/<id>/`, carried in the engine
//! (the computer does the work; every device gets the files by `addon.files`), so the engine and every app version
//! that talks to it offer the same examples. A file added to a folder there must be added to [`EXAMPLES`] too: the
//! test `every_example_file_is_carried` holds the two to each other.

use std::collections::BTreeMap;

use serde_json::{Value, json};

/// One example: its id (the folder's name, the manifest's `id`) and its files by path.
pub struct Example {
    pub id: &'static str,
    pub files: &'static [(&'static str, &'static [u8])],
}

macro_rules! example {
    ($id:literal: $($path:literal),+ $(,)?) => {
        Example { id: $id, files: &[$(($path, include_bytes!(concat!("../../addons/examples/", $id, "/", $path)))),+] }
    };
}

/// Every example, in the order Examples lists them.
pub static EXAMPLES: &[Example] = &[
    example!("standup": "addon.json", "logic.js"),
    example!("today": "addon.json", "today.html"),
    example!("checklist": "addon.json", "list.html"),
    example!("run-tests": "addon.json", "logic.js", "pane.html"),
    example!("deploy-status": "addon.json", "logic.js", "pane.html"),
    example!("openrouter-credits": "addon.json", "logic.js"),
];

/// The example with this id.
pub fn example(id: &str) -> Option<&'static Example> {
    EXAMPLES.iter().find(|e| e.id == id)
}

/// The SHA-256 of some bytes, in lowercase hex.
pub fn sha256_hex(bytes: &[u8]) -> String {
    ring::digest::digest(&ring::digest::SHA256, bytes).as_ref().iter().map(|b| format!("{b:02x}")).collect()
}

/// ADDONS.md §2: a bundle's hash is the SHA-256 of its sorted `path\0sha256\n` lines.
pub fn bundle_hash<'a>(files: impl IntoIterator<Item = (&'a str, &'a [u8])>) -> String {
    let mut lines: Vec<String> = files.into_iter().map(|(p, b)| format!("{p}\0{}\n", sha256_hex(b))).collect();
    lines.sort();
    sha256_hex(lines.concat().as_bytes())
}

impl Example {
    /// Its `addon.json`, read.
    pub fn manifest(&self) -> Value {
        let text = self.text("addon.json").expect("every example has addon.json");
        serde_json::from_str(text).expect("every example's manifest is JSON")
    }

    /// A file as text (every example's files are UTF-8).
    pub fn text(&self, path: &str) -> Option<&'static str> {
        self.files.iter().find(|(p, _)| *p == path).and_then(|(_, b)| std::str::from_utf8(b).ok())
    }

    /// Every file but the manifest, base64, as `addon.files` and a `.lumen-addon` file hold them.
    pub fn files_b64(&self) -> BTreeMap<String, String> {
        self.files.iter().filter(|(p, _)| *p != "addon.json").map(|(p, b)| ((*p).to_string(), crate::util::b64_encode(b))).collect()
    }

    /// Its hash (§2), over every file, the manifest included.
    pub fn hash(&self) -> String {
        bundle_hash(self.files.iter().map(|(p, b)| (*p, *b)))
    }

    /// The example as a `.lumen-addon` file (§2), which is what `addon.install` and Import take.
    pub fn as_file(&self) -> Value {
        json!({"format": "lumen-addon-file/1", "manifest": self.manifest(), "files": self.files_b64()})
    }

    /// Its `look` parts: each part's id and the text of the theme file it names.
    pub fn looks(&self) -> Vec<(String, &'static str)> {
        let m = self.manifest();
        m["parts"]
            .as_array()
            .into_iter()
            .flatten()
            .filter(|p| p["kind"] == "look")
            .filter_map(|p| Some((p["id"].as_str()?.to_string(), self.text(p["theme"].as_str()?)?)))
            .collect()
    }
}

/// Examples' list for Settings → Add-ons → Examples: what each is, before it is installed.
pub fn summaries() -> Vec<Value> {
    EXAMPLES
        .iter()
        .map(|e| {
            let m = e.manifest();
            json!({
                "id": e.id, "name": m["name"], "version": m["version"], "description": m["description"],
                "icon": m["icon"], "hash": e.hash(),
                "parts": m["parts"].as_array().into_iter().flatten().map(|p| json!({"kind": p["kind"], "id": p["id"], "on": p.get("on").cloned().unwrap_or(json!(["all"]))})).collect::<Vec<_>>(),
                "asks": m["permissions"],
            })
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_example_file_is_carried() {
        let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("addons/examples");
        let mut on_disk: Vec<String> = Vec::new();
        for d in std::fs::read_dir(&root).unwrap() {
            let d = d.unwrap().path();
            for f in std::fs::read_dir(&d).unwrap() {
                let f = f.unwrap().path();
                on_disk.push(format!("{}/{}", d.file_name().unwrap().to_string_lossy(), f.file_name().unwrap().to_string_lossy()));
            }
        }
        on_disk.sort();
        let mut carried: Vec<String> = EXAMPLES.iter().flat_map(|e| e.files.iter().map(move |(p, _)| format!("{}/{p}", e.id))).collect();
        carried.sort();
        assert_eq!(on_disk, carried, "a file in addons/examples is not in EXAMPLES, or the other way round");
    }

    #[test]
    fn bundled_examples_pass_the_installer() {
        for e in super::super::examples::bundled() {
            let problems=super::super::look::check_with_looks(&e.manifest,&e.files);
            assert!(problems.is_empty(),"{}: {problems:?}",e.manifest["id"]);
        }
    }

    #[test]
    fn each_example_is_its_folder() {
        assert!(EXAMPLES.len() >= 6);
        for e in EXAMPLES {
            assert_eq!(e.manifest()["id"], e.id);
            assert_eq!(e.manifest()["format"], "lumen-addon/1");
        }
    }

    #[test]
    fn the_hash_is_the_sorted_lines() {
        // Two files, given in either order, hash the same; a changed byte changes it.
        let a = bundle_hash([("b.js", b"x".as_slice()), ("addon.json", b"{}".as_slice())]);
        let b = bundle_hash([("addon.json", b"{}".as_slice()), ("b.js", b"x".as_slice())]);
        assert_eq!(a, b);
        assert_ne!(a, bundle_hash([("addon.json", b"{}".as_slice()), ("b.js", b"y".as_slice())]));
        assert_eq!(sha256_hex(b""), "e3b0c44298fc1c149afbf4c8996fb92427ae41e4649b934ca495991b7852b855");
    }
}
