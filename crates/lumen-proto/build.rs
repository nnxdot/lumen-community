//! The built-in themes (`docs/THEMES.md`): every file in the app's `src/lib/theme/builtin/` folder, so the engine and
//! the app keep one copy. A file added there (Phosphor's, by its own lane) is built in by the next build; nothing here
//! names one.

use std::{env, fs, path::Path};

fn main() {
    let dir = Path::new(&env::var("CARGO_MANIFEST_DIR").unwrap()).join("../../app/src/lib/theme/builtin");
    println!("cargo:rerun-if-changed={}", dir.display());
    let mut files: Vec<_> = fs::read_dir(&dir)
        .map(|r| {
            r.filter_map(|e| e.ok()).map(|e| e.path()).filter(|p| p.extension().is_some_and(|x| x == "json")).collect()
        })
        .unwrap_or_default();
    files.sort();
    let mut out = String::from(
        "/// Every built-in theme file: its file name without `.json`, and its text.\npub static BUILTIN_THEMES: &[(&str, &str)] = &[\n",
    );
    for f in &files {
        let stem = f.file_stem().unwrap().to_string_lossy();
        let abs = fs::canonicalize(f).unwrap();
        out.push_str(&format!("    ({stem:?}, include_str!({:?})),\n", abs.to_string_lossy()));
    }
    out.push_str("];\n");
    // The directory watch covers edits, additions and removals. Keep the generated
    // index stable when only theme contents change (include_str! tracks each file).
    let index = Path::new(&env::var("OUT_DIR").unwrap()).join("builtin_themes.rs");
    if fs::read_to_string(&index).ok().as_deref() != Some(&out) {
        fs::write(index, out).unwrap();
    }
}
