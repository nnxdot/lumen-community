//! PROTOCOL-2.md, "The Files panel": `files.list`, `files.read`, `files.write` and `files.open` stay inside the
//! thread's own folder however a path is written (`..`, an absolute path, a drive, a link that leads out), write only
//! Markdown and `.mcp.json`, only over the very file an edit began from, and open things with the system's own
//! programs (stand-ins here: nothing real is ever started).

mod common;

use common::*;
use lumen_client::Error;
use lumen_proto::*;

async fn list(c: &lumen_client::Client, tid: &str, dir: &str) -> Result<FilesListReply, Error> {
    c.call::<FilesList>(FilesListParams { thread_id: tid.into(), dir: dir.into(), from: None }).await
}
async fn read(c: &lumen_client::Client, tid: &str, path: &str) -> Result<FilesReadReply, Error> {
    c.call::<FilesRead>(FilesReadParams { thread_id: tid.into(), path: path.into() }).await
}
async fn write(
    c: &lumen_client::Client,
    tid: &str,
    path: &str,
    text: &str,
    version: Option<&str>,
) -> Result<FilesWriteReply, Error> {
    c.call::<FilesWrite>(FilesWriteParams {
        thread_id: tid.into(),
        path: path.into(),
        text: text.into(),
        version: version.map(String::from),
    })
    .await
}
async fn open(c: &lumen_client::Client, tid: &str, path: &str, how: FileOpenHow) -> Result<Empty, Error> {
    c.call::<FilesOpen>(FilesOpenParams { thread_id: tid.into(), path: path.into(), how, editor: None }).await
}

fn refused<T: std::fmt::Debug>(r: Result<T, Error>) -> String {
    match r {
        Err(Error::Api { code: ErrorCode::BadRequest | ErrorCode::NotFound, message }) => message,
        other => panic!("not refused: {other:?}"),
    }
}

fn names(r: &FilesListReply) -> Vec<String> {
    r.entries.iter().map(|e| e.name.clone()).collect()
}

/// Every way out of the project a path can be written: each is refused, and nothing outside is read or written.
const WAYS_OUT: &[&str] = &[
    "../outside/secret.md",
    "src/../../outside/secret.md",
    "./CLAUDE.md",
    "src//main.rs",
    "src/./main.rs",
    "..",
    "~/secret.md",
    "C:/outside/secret.md",
    "C:\\outside\\secret.md",
    "src\\..\\..\\outside\\secret.md",
    "file:///etc/passwd",
    "/etc/passwd",
];

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn the_files_panel_reads_and_writes_only_inside_the_threads_folder() {
    let h = Harness::new().await;
    let (c, snap, mut ev) = h.client().await;
    assert!(snap.engine.features.iter().any(|f| f == FEATURE_FILES_PANEL), "{:?}", snap.engine.features);
    let repo = h.repo("proj");
    std::fs::create_dir_all(repo.join("src/deep/er")).unwrap();
    std::fs::create_dir_all(repo.join("docs")).unwrap();
    std::fs::write(repo.join("src/main.rs"), "fn main() {}\n").unwrap();
    std::fs::write(repo.join("src/deep/er/x.ts"), "export const x = 1;\n").unwrap();
    std::fs::write(repo.join("AGENTS.md"), "# Agents\n").unwrap();
    std::fs::write(repo.join("docs/guide.md"), "Line one\r\nLine two\r\n").unwrap();
    std::fs::write(repo.join("logo.bin"), b"\x89PNG\0\0\0binary").unwrap();
    std::fs::write(repo.join("package.json"), "{}").unwrap();
    // Outside the project: what must never be read or written.
    let outside = h.tmp.path().join("outside");
    std::fs::create_dir_all(&outside).unwrap();
    std::fs::write(outside.join("secret.md"), "SECRET").unwrap();
    let p = c
        .call::<ProjectAdd>(ProjectAddParams { path: repo.to_string_lossy().into_owned(), name: None })
        .await
        .unwrap()
        .project;
    let tid = c.create_thread(create(Some(&p.id), Access::Auto, "hi")).await.unwrap();
    ev.until_run_ends(&tid).await;

    // The tree, a folder at a time: folders first, then files, each by name; .git is not listed.
    let top = list(&c, &tid, "").await.unwrap();
    let want: Vec<&str> = vec!["docs", "src", "AGENTS.md", "logo.bin", "package.json", "README.md"];
    assert_eq!(names(&top), want, "{top:?}");
    assert_eq!(top.root, std::fs::canonicalize(&repo).unwrap().to_string_lossy());
    assert_eq!(top.entries[0].kind, FileKind::Folder);
    assert_eq!(top.entries[2].size, Some(9));
    assert_eq!(names(&list(&c, &tid, "src/deep").await.unwrap()), vec!["er"]);
    assert_eq!(names(&list(&c, &tid, "src/deep/er").await.unwrap()), vec!["x.ts"]);

    // A file read whole, with its version; text that is not text is said so.
    let r = read(&c, &tid, "src/main.rs").await.unwrap();
    assert_eq!((r.kind, r.text.as_deref(), r.editable), (FileTextKind::Text, Some("fn main() {}\n"), false));
    assert_eq!(r.path, std::fs::canonicalize(repo.join("src/main.rs")).unwrap().to_string_lossy());
    assert_eq!(read(&c, &tid, "logo.bin").await.unwrap().kind, FileTextKind::Binary);
    let agents = read(&c, &tid, "AGENTS.md").await.unwrap();
    assert!(agents.editable);

    // Every way out, for every method: refused in words, and the secret never read nor changed.
    for way in WAYS_OUT {
        refused(read(&c, &tid, way).await);
        refused(list(&c, &tid, way).await);
        let w = write(&c, &tid, way, "PWNED", None).await;
        assert!(w.is_err(), "{way}: {w:?}");
        assert!(open(&c, &tid, way, FileOpenHow::App).await.is_err(), "{way}");
    }
    assert_eq!(std::fs::read_to_string(outside.join("secret.md")).unwrap(), "SECRET");

    // Through links inside the project that lead out: listed as links, never followed, never written through.
    #[cfg(unix)]
    {
        std::os::unix::fs::symlink(&outside, repo.join("out-folder")).unwrap();
        std::os::unix::fs::symlink(outside.join("secret.md"), repo.join("NOTES.md")).unwrap();
        std::os::unix::fs::symlink(repo.join("AGENTS.md"), repo.join("CLAUDE.md")).unwrap();
        let top = list(&c, &tid, "").await.unwrap();
        let kind = |n: &str| top.entries.iter().find(|e| e.name == n).map(|e| (e.kind, e.link));
        assert_eq!(kind("out-folder"), Some((FileKind::Link, false)));
        assert_eq!(kind("NOTES.md"), Some((FileKind::Link, false)));
        // A link from CLAUDE.md to AGENTS.md, inside: listed as the file it is, and written through.
        assert_eq!(kind("CLAUDE.md"), Some((FileKind::File, true)));
        refused(list(&c, &tid, "out-folder").await);
        refused(read(&c, &tid, "out-folder/secret.md").await);
        refused(read(&c, &tid, "NOTES.md").await);
        assert!(write(&c, &tid, "NOTES.md", "PWNED", None).await.is_err());
        let v = read(&c, &tid, "NOTES.md").await.map(|r| r.version).unwrap_or_default();
        assert!(write(&c, &tid, "NOTES.md", "PWNED", Some(&v)).await.is_err());
        assert!(write(&c, &tid, "out-folder/new.md", "PWNED", None).await.is_err());
        assert!(!outside.join("new.md").exists());
        assert!(open(&c, &tid, "NOTES.md", FileOpenHow::Reveal).await.is_err());
        let claude = read(&c, &tid, "CLAUDE.md").await.unwrap();
        assert!(claude.editable);
        write(&c, &tid, "CLAUDE.md", "# Agents, both\n", Some(&claude.version)).await.unwrap();
        assert_eq!(std::fs::read_to_string(repo.join("AGENTS.md")).unwrap(), "# Agents, both\n");
        assert!(std::fs::symlink_metadata(repo.join("CLAUDE.md")).unwrap().file_type().is_symlink());
        // A link that is named as Markdown but leads to a file that is not, inside: not written through.
        std::os::unix::fs::symlink(repo.join("src/main.rs"), repo.join("main.md")).unwrap();
        let m = read(&c, &tid, "main.md").await.unwrap();
        assert!(!m.editable);
        assert!(write(&c, &tid, "main.md", "PWNED", Some(&m.version)).await.is_err());
        assert_eq!(std::fs::read_to_string(repo.join("src/main.rs")).unwrap(), "fn main() {}\n");
        for l in ["out-folder", "NOTES.md", "CLAUDE.md", "main.md"] {
            std::fs::remove_file(repo.join(l)).unwrap();
        }
    }
    assert_eq!(std::fs::read_to_string(outside.join("secret.md")).unwrap(), "SECRET");

    // Writing: only Markdown and .mcp.json at the top; only over the file the edit began from.
    let words = refused(write(&c, &tid, "src/main.rs", "PWNED", Some(&r.version)).await);
    assert!(words.contains("Markdown"), "{words}");
    refused(write(&c, &tid, "package.json", "{}", None).await);
    refused(write(&c, &tid, "docs/.mcp.json", "{}", None).await);
    // A new CLAUDE.md where there is none.
    let made = write(&c, &tid, "CLAUDE.md", "# Project instructions\n", None).await.unwrap();
    assert_eq!(std::fs::read_to_string(repo.join("CLAUDE.md")).unwrap(), "# Project instructions\n");
    // Made again over the one there: refused.
    assert!(matches!(
        write(&c, &tid, "CLAUDE.md", "again", None).await,
        Err(Error::Api { code: ErrorCode::Conflict, .. })
    ));
    // The agent changes it meanwhile: the old version is refused, the file kept as the agent wrote it.
    std::fs::write(repo.join("CLAUDE.md"), "# The agent's own\n").unwrap();
    let stale = write(&c, &tid, "CLAUDE.md", "mine", Some(&made.version)).await;
    assert!(matches!(stale, Err(Error::Api { code: ErrorCode::Conflict, .. })), "{stale:?}");
    assert_eq!(std::fs::read_to_string(repo.join("CLAUDE.md")).unwrap(), "# The agent's own\n");
    let now = read(&c, &tid, "CLAUDE.md").await.unwrap();
    let saved = write(&c, &tid, "CLAUDE.md", "mine", Some(&now.version)).await.unwrap();
    assert_eq!(read(&c, &tid, "CLAUDE.md").await.unwrap().version, saved.version);
    // Windows line ends are kept.
    let g = read(&c, &tid, "docs/guide.md").await.unwrap();
    write(&c, &tid, "docs/guide.md", "Line one\nLine two\nLine three\n", Some(&g.version)).await.unwrap();
    assert_eq!(std::fs::read_to_string(repo.join("docs/guide.md")).unwrap(), "Line one\r\nLine two\r\nLine three\r\n");
    // .mcp.json at the top; a new Markdown file in a folder that is there, and not in one that is not.
    write(&c, &tid, ".mcp.json", "{\"mcpServers\":{}}", None).await.unwrap();
    write(&c, &tid, "docs/new.md", "new", None).await.unwrap();
    refused(write(&c, &tid, "nowhere/new.md", "new", None).await);
    // Too big.
    let big = "x".repeat(FILES_TEXT_BYTES as usize + 1);
    refused(write(&c, &tid, "docs/big.md", &big, None).await);
    // No temporary file is left behind.
    assert!(std::fs::read_dir(&repo).unwrap().all(|e| !e.unwrap().file_name().to_string_lossy().contains(".lumen-")));

    // A file over 1 MB is not read as text; a thread that is not there; a folder is not a file.
    std::fs::write(repo.join("huge.log"), vec![b'a'; FILES_TEXT_BYTES as usize + 10]).unwrap();
    let huge = read(&c, &tid, "huge.log").await.unwrap();
    assert_eq!((huge.kind, huge.text, huge.editable), (FileTextKind::Big, None, false));
    assert!(matches!(read(&c, "t-none", "src/main.rs").await, Err(Error::Api { code: ErrorCode::NotFound, .. })));
    refused(read(&c, &tid, "src").await);
    refused(list(&c, &tid, "src/main.rs").await);

    // Another thread's project is not this one's.
    let other = h.repo("other");
    std::fs::write(other.join("theirs.md"), "THEIRS").unwrap();
    refused(read(&c, &tid, &std::fs::canonicalize(other.join("theirs.md")).unwrap().to_string_lossy()).await);
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn a_worktree_threads_panel_shows_its_worktree() {
    let h = Harness::new().await;
    let (c, _snap, mut ev) = h.client().await;
    let repo = h.repo("wt");
    std::fs::write(repo.join("main.txt"), "main").unwrap();
    git(&repo, &["add", "-A"]);
    git(&repo, &["commit", "-q", "-m", "one"]);
    let p = c
        .call::<ProjectAdd>(ProjectAddParams { path: repo.to_string_lossy().into_owned(), name: None })
        .await
        .unwrap()
        .project;
    let mut params = create(Some(&p.id), Access::Auto, "hi");
    params.worktree = Some(true);
    let tid = c.create_thread(params).await.unwrap();
    ev.until_run_ends(&tid).await;
    let top = list(&c, &tid, "").await.unwrap();
    assert_ne!(top.root, std::fs::canonicalize(&repo).unwrap().to_string_lossy(), "the worktree, not the project");
    assert!(names(&top).contains(&"main.txt".to_string()));
    // A file written in the worktree is not in the project.
    write(&c, &tid, "CLAUDE.md", "worktree's", None).await.unwrap();
    assert!(!repo.join("CLAUDE.md").exists());
    // The project's own folder is outside this thread's folder.
    refused(read(&c, &tid, &std::fs::canonicalize(repo.join("main.txt")).unwrap().to_string_lossy()).await);
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn a_big_folder_comes_a_page_at_a_time() {
    let h = Harness::new().await;
    let (c, _snap, mut ev) = h.client().await;
    let repo = h.repo("big");
    std::fs::create_dir_all(repo.join("many")).unwrap();
    for i in 0..2500 {
        std::fs::write(repo.join("many").join(format!("f{i:05}.txt")), "").unwrap();
    }
    let p = c
        .call::<ProjectAdd>(ProjectAddParams { path: repo.to_string_lossy().into_owned(), name: None })
        .await
        .unwrap()
        .project;
    let tid = c.create_thread(create(Some(&p.id), Access::Auto, "hi")).await.unwrap();
    ev.until_run_ends(&tid).await;
    let first = list(&c, &tid, "many").await.unwrap();
    assert_eq!((first.total, first.entries.len()), (2500, FILES_PAGE as usize));
    let last = c
        .call::<FilesList>(FilesListParams { thread_id: tid.clone(), dir: "many".into(), from: Some(2000) })
        .await
        .unwrap();
    assert_eq!((last.entries.len(), last.entries[0].name.as_str()), (500, "f02000.txt"));
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn files_open_with_the_systems_programs_and_never_run_a_program() {
    let tmp = TempDir::new("files-open");
    // Stand-ins for the system's openers and an editor's program: each logs what it was started with.
    let standin = StandIn::new(tmp.path(), &["xdg-open", "open", "explorer", "code"]);
    let h = Harness::with_agents(&standin, tmp).await;
    let (c, _snap, mut ev) = h.client().await;
    let repo = h.repo("open");
    std::fs::create_dir_all(repo.join("docs")).unwrap();
    std::fs::write(repo.join("docs/plan.pdf"), "%PDF").unwrap();
    std::fs::write(repo.join("build.sh"), "#!/bin/sh\necho hi\n").unwrap();
    std::fs::write(repo.join("setup.exe"), "MZ").unwrap();
    let p = c
        .call::<ProjectAdd>(ProjectAddParams { path: repo.to_string_lossy().into_owned(), name: None })
        .await
        .unwrap()
        .project;
    let tid = c.create_thread(create(Some(&p.id), Access::Auto, "hi")).await.unwrap();
    ev.until_run_ends(&tid).await;
    let opener = if cfg!(target_os = "macos") {
        "open"
    } else if cfg!(windows) {
        "explorer"
    } else {
        "xdg-open"
    };
    let real = |rel: &str| std::fs::canonicalize(repo.join(rel)).unwrap().to_string_lossy().into_owned();
    let started =
        |name: &str| standin.log(name).into_iter().filter_map(|e| e["argv"].as_array().cloned()).collect::<Vec<_>>();
    let wait = |name: &'static str, n: usize| {
        let s = &standin;
        async move {
            for _ in 0..200 {
                if s.log(name).iter().filter(|e| e["argv"].is_array()).count() >= n {
                    return;
                }
                tokio::time::sleep(std::time::Duration::from_millis(20)).await;
            }
            panic!("{name} was not started {n} times");
        }
    };

    // The editors found are offered with the top folder.
    let top = list(&c, &tid, "").await.unwrap();
    assert_eq!(top.editors.iter().map(|e| e.id.as_str()).collect::<Vec<_>>(), vec!["vscode"]);

    open(&c, &tid, "docs/plan.pdf", FileOpenHow::App).await.unwrap();
    wait(opener, 1).await;
    assert_eq!(started(opener).last().unwrap().last().unwrap(), &serde_json::json!(real("docs/plan.pdf")));
    open(&c, &tid, "docs/plan.pdf", FileOpenHow::Reveal).await.unwrap();
    wait(opener, 2).await;
    let shown =
        started(opener).last().unwrap().iter().map(|a| a.as_str().unwrap().to_string()).collect::<Vec<_>>().join(" ");
    assert!(shown.contains(&real("docs")), "{shown}");
    // The project's own folder, in the editor.
    open(&c, &tid, "", FileOpenHow::Editor).await.unwrap();
    wait("code", 1).await;
    assert_eq!(started("code").last().unwrap(), &vec![serde_json::json!(real("."))]);

    // A program or a script is never opened in its own app (it would run); shown in its folder, it may be.
    let before = started(opener).len();
    for f in ["build.sh", "setup.exe"] {
        let words = refused(open(&c, &tid, f, FileOpenHow::App).await);
        assert!(words.contains("would run"), "{words}");
    }
    tokio::time::sleep(std::time::Duration::from_millis(200)).await;
    assert_eq!(started(opener).len(), before);
    open(&c, &tid, "build.sh", FileOpenHow::Reveal).await.unwrap();
    // An editor that is not there.
    let none = c
        .call::<FilesOpen>(FilesOpenParams {
            thread_id: tid.clone(),
            path: "".into(),
            how: FileOpenHow::Editor,
            editor: Some("zed".into()),
        })
        .await;
    assert!(matches!(none, Err(Error::Api { code: ErrorCode::Unavailable, .. })), "{none:?}");
}

/// Round 16 (lane ghlinks): the paths a reply names, asked in one call: as the agent wrote them (relative, absolute,
/// Windows' with either slash, `~/`), each said a file, a folder, a program or nothing; the computer's own app opens
/// one through the system's programs (stand-ins here) and runs a program only when asked to run it.
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn the_paths_a_reply_names_are_checked_in_one_call_and_opened_by_the_computers_own_app() {
    let tmp = TempDir::new("paths");
    let standin = StandIn::new(tmp.path(), &["xdg-open", "open", "explorer"]);
    let h = Harness::with_agents(&standin, tmp).await;
    let (c, snap, mut ev) = h.client().await;
    assert!(snap.engine.features.iter().any(|f| f == FEATURE_REPLY_PATHS), "{:?}", snap.engine.features);
    let repo = h.repo("demo");
    std::fs::create_dir_all(repo.join("build/operator/Live/DEMO")).unwrap();
    std::fs::create_dir_all(repo.join("src")).unwrap();
    std::fs::write(repo.join("build/operator/Live/DEMO/demo-app.exe"), "MZ").unwrap();
    std::fs::write(repo.join("src/app.ts"), "export const a = 1;\n").unwrap();
    std::fs::write(repo.join("logo.png"), [0x89, b'P', b'N', b'G', 0, 1, 2]).unwrap();
    let marker = repo.join("ran.txt");
    std::fs::write(repo.join("run-me.sh"), format!("#!/bin/sh\necho ran > '{}'\n", marker.to_string_lossy())).unwrap();
    let p = c.call::<ProjectAdd>(ProjectAddParams { path: repo.to_string_lossy().into_owned(), name: None }).await.unwrap().project;
    let tid = c.create_thread(create(Some(&p.id), Access::Auto, "hi")).await.unwrap();
    ev.until_run_ends(&tid).await;
    let real = std::fs::canonicalize(&repo).unwrap();
    let abs = |rel: &str| real.join(rel).to_string_lossy().into_owned();
    // As a Windows agent writes it: back slashes on Windows, and the same path with forward slashes.
    let exe_native = abs(if cfg!(windows) { r"build\operator\Live\DEMO\demo-app.exe" } else { "build/operator/Live/DEMO/demo-app.exe" });
    let exe_forward = exe_native.replace('\\', "/");
    let check = |paths: Vec<String>| c.call::<PathsCheck>(PathsCheckParams { thread_id: tid.clone(), paths });
    let asked = vec![
        "src/app.ts".to_string(),
        abs("src/app.ts"),
        exe_native.clone(),
        exe_forward.clone(),
        "build".into(),
        abs("logo.png"),
        "src/gone.ts".into(),
        r"C:\Users\dev\Documents\REPOS\demo\build\operator\Live\DEMO\demo-app.exe".into(),
        r"\\server\share\demo-app.exe".into(),
        "../outside.txt".into(),
        "https://example.com/a.ts".into(),
    ];
    let r = check(asked.clone()).await.unwrap().paths;
    let kinds: Vec<PathKind> = r.iter().map(|x| x.kind).collect();
    use PathKind::*;
    // Her picture's path is not on this test's computer (on a Mac or Linux it is not even a path here).
    assert_eq!(kinds, vec![File, File, Program, Program, Folder, File, Missing, Missing, Missing, Missing, Missing], "{r:?}");
    assert_eq!(r.iter().map(|x| x.path.as_str()).collect::<Vec<_>>(), asked.iter().map(String::as_str).collect::<Vec<_>>());
    assert_eq!((r[0].rel.as_deref(), r[0].text), (Some("src/app.ts"), true));
    assert_eq!(r[1].rel.as_deref(), Some("src/app.ts"));
    assert_eq!(r[2].rel.as_deref(), Some("build/operator/Live/DEMO/demo-app.exe"));
    assert_eq!(r[3].rel.as_deref(), Some("build/operator/Live/DEMO/demo-app.exe"));
    assert!(!r[5].text);
    // At most 64 at once.
    let many = (0..65).map(|i| format!("f{i}")).collect();
    assert!(matches!(check(many).await, Err(Error::Api { code: ErrorCode::BadRequest, .. })));

    // Opened by the computer's own app: shown in its folder, a folder or a picture with the system, never a program.
    let opener = if cfg!(target_os = "macos") {
        "open"
    } else if cfg!(windows) {
        "explorer"
    } else {
        "xdg-open"
    };
    let open = |path: &str, how| c.call::<PathsOpen>(PathsOpenParams { thread_id: tid.clone(), path: path.into(), how });
    let starts = || standin.log(opener).into_iter().filter(|e| e["argv"].is_array()).count();
    open(&exe_native, PathOpenHow::Reveal).await.unwrap();
    open("build", PathOpenHow::App).await.unwrap();
    open(&abs("logo.png"), PathOpenHow::App).await.unwrap();
    for _ in 0..200 {
        if starts() >= 3 {
            break;
        }
        tokio::time::sleep(std::time::Duration::from_millis(20)).await;
    }
    assert_eq!(starts(), 3, "{:?}", standin.log(opener));
    let said = refused(open(&exe_native, PathOpenHow::App).await);
    assert!(said.contains("would run"), "{said}");
    assert!(refused(open("src/app.ts", PathOpenHow::Run).await).contains("Only a program"));
    assert!(matches!(open("src/gone.ts", PathOpenHow::Reveal).await, Err(Error::Api { code: ErrorCode::NotFound, .. })));
    tokio::time::sleep(std::time::Duration::from_millis(150)).await;
    assert_eq!(starts(), 3);
    assert!(!marker.exists());
    // Run, asked for: the script runs in its own folder.
    #[cfg(unix)]
    {
        open("run-me.sh", PathOpenHow::Run).await.unwrap();
        for _ in 0..200 {
            if marker.exists() {
                break;
            }
            tokio::time::sleep(std::time::Duration::from_millis(20)).await;
        }
        assert!(marker.exists(), "the script was not run");
    }
}
