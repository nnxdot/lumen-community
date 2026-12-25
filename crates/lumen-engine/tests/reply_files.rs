//! PROTOCOL-2.md, "A file a reply points to": `thread.file` reads a picture or a model from inside the thread's
//! project and its own folders, and nothing else, however the path is written.

mod common;

use common::*;
use lumen_client::Error;
use lumen_proto::*;

const PNG: &[u8] = b"\x89PNG\r\n\x1a\n\0\0\0\rIHDR\0\0\0\x01\0\0\0\x01\x08\x06\0\0\0\x1f\x15\xc4\x89";

async fn read(c: &lumen_client::Client, tid: &str, path: &str) -> Result<ThreadFileReply, Error> {
    c.call::<ThreadFile>(ThreadFileParams { thread_id: tid.into(), path: path.into(), from: 0, limit: 256 * 1024 }).await
}

fn refused(r: Result<ThreadFileReply, Error>) -> String {
    match r {
        Err(Error::Api { code: ErrorCode::BadRequest | ErrorCode::NotFound, message }) => message,
        other => panic!("read: {other:?}"),
    }
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn a_reply_shows_files_from_its_own_folders_and_nowhere_else() {
    let h = Harness::new().await;
    let (c, _snap, mut ev) = h.client().await;
    let repo = h.repo("proj");
    std::fs::create_dir_all(repo.join("out")).unwrap();
    std::fs::write(repo.join("out/shot.png"), PNG).unwrap();
    std::fs::write(repo.join("out/diagram.svg"), "<?xml version=\"1.0\"?>\n<svg xmlns=\"http://www.w3.org/2000/svg\"/>").unwrap();
    std::fs::write(repo.join("out/cube.ply"), "ply\nformat ascii 1.0\nend_header\n").unwrap();
    // A note and a key dressed as pictures, and a folder.
    std::fs::write(repo.join(".env.png"), "OPENAI_API_KEY=sk-not-real").unwrap();
    std::fs::write(repo.join("notes.md"), "# notes").unwrap();
    std::fs::create_dir_all(repo.join("folder.png")).unwrap();
    // Outside the project: a real picture that must never be read.
    let outside = h.tmp.path().join("outside");
    std::fs::create_dir_all(&outside).unwrap();
    std::fs::write(outside.join("secret.png"), PNG).unwrap();
    let p = c
        .call::<ProjectAdd>(ProjectAddParams { path: repo.to_string_lossy().into_owned(), name: None })
        .await
        .unwrap()
        .project;
    let tid = c.create_thread(create(Some(&p.id), Access::Auto, "hi")).await.unwrap();
    ev.until_run_ends(&tid).await;

    // Relative to the thread's folder, absolute inside it, and as a file:// address.
    let r = read(&c, &tid, "out/shot.png").await.unwrap();
    assert_eq!((r.mime.as_str(), r.total, r.name.as_str()), ("image/png", PNG.len() as u64, "shot.png"));
    assert_eq!(lumen_engine::util::b64_decode(&r.data).unwrap(), PNG);
    let real = std::fs::canonicalize(repo.join("out/shot.png")).unwrap();
    assert_eq!(r.path, real.to_string_lossy());
    assert_eq!(read(&c, &tid, &real.to_string_lossy()).await.unwrap().total, PNG.len() as u64);
    assert_eq!(read(&c, &tid, "./out/../out/shot.png").await.unwrap().total, PNG.len() as u64);
    assert_eq!(read(&c, &tid, "out/diagram.svg").await.unwrap().mime, "image/svg+xml");
    assert_eq!(read(&c, &tid, "out/cube.ply").await.unwrap().mime, "model/ply");
    #[cfg(unix)]
    assert_eq!(read(&c, &tid, &format!("file://{}", real.to_string_lossy())).await.unwrap().mime, "image/png");

    // In pieces.
    let piece = c
        .call::<ThreadFile>(ThreadFileParams { thread_id: tid.clone(), path: "out/shot.png".into(), from: 8, limit: 4 })
        .await
        .unwrap();
    assert_eq!(lumen_engine::util::b64_decode(&piece.data).unwrap(), &PNG[8..12]);
    assert_eq!(piece.total, PNG.len() as u64);

    // Outside the thread's folders, however it is written: refused in words, the bytes never read.
    let secret = std::fs::canonicalize(outside.join("secret.png")).unwrap();
    let words = refused(read(&c, &tid, &secret.to_string_lossy()).await);
    assert!(words.contains("inside the thread's project"), "{words}");
    refused(read(&c, &tid, "../outside/secret.png").await);
    refused(read(&c, &tid, "out/../../outside/secret.png").await);
    refused(read(&c, &tid, &format!("file://{}", secret.to_string_lossy())).await);
    refused(read(&c, &tid, "~/secret.png").await);
    refused(read(&c, &tid, "https://example.invalid/a.png").await);
    refused(read(&c, &tid, "").await);
    // Through a link inside the project that points out of it.
    #[cfg(unix)]
    {
        std::os::unix::fs::symlink(&outside, repo.join("out/link")).unwrap();
        std::os::unix::fs::symlink(outside.join("secret.png"), repo.join("out/also.png")).unwrap();
        refused(read(&c, &tid, "out/link/secret.png").await);
        refused(read(&c, &tid, "out/also.png").await);
    }
    // Not a picture: a note, a key renamed, a folder, nothing there.
    refused(read(&c, &tid, "notes.md").await);
    refused(read(&c, &tid, "README.md").await);
    let words = refused(read(&c, &tid, ".env.png").await);
    assert!(words.contains("not a picture"), "{words}");
    refused(read(&c, &tid, "folder.png").await);
    refused(read(&c, &tid, "out/none.png").await);
    // Too big.
    let big = std::fs::File::create(repo.join("out/big.png")).unwrap();
    big.set_len(THREAD_FILE_BYTES + 1).unwrap();
    refused(read(&c, &tid, "out/big.png").await);
    // A limit out of range, a thread that is not there.
    let r = c
        .call::<ThreadFile>(ThreadFileParams { thread_id: tid.clone(), path: "out/shot.png".into(), from: 0, limit: 0 })
        .await;
    assert!(matches!(r, Err(Error::Api { code: ErrorCode::BadRequest, .. })), "{r:?}");
    assert!(matches!(read(&c, "t-none", "out/shot.png").await, Err(Error::Api { code: ErrorCode::NotFound, .. })));

    // Another thread's project is not this thread's.
    let other = h.repo("other");
    std::fs::write(other.join("theirs.png"), PNG).unwrap();
    refused(read(&c, &tid, &std::fs::canonicalize(other.join("theirs.png")).unwrap().to_string_lossy()).await);

    // A thread with no project: its own folder, and nothing beside it.
    let lone = c.create_thread(create(None, Access::Auto, "hi")).await.unwrap();
    ev.until_run_ends(&lone).await;
    let own = h.home().join("threads").join(&lone);
    std::fs::create_dir_all(&own).unwrap();
    std::fs::write(own.join("mine.png"), PNG).unwrap();
    assert_eq!(read(&c, &lone, "mine.png").await.unwrap().mime, "image/png");
    refused(read(&c, &lone, &std::fs::canonicalize(repo.join("out/shot.png")).unwrap().to_string_lossy()).await);
    std::fs::write(h.home().join("threads").join("beside.png"), PNG).unwrap();
    refused(read(&c, &lone, "../beside.png").await);
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn the_engine_says_it_reads_reply_files() {
    let h = Harness::new().await;
    let (_c, snap, _ev) = h.client().await;
    assert!(snap.engine.features.iter().any(|f| f == feature::REPLY_FILES), "{:?}", snap.engine.features);
}

/// Round 15, lane visuals (part 6): a picture or a model outside the thread's folders shows when the thread itself
/// named that very path (here the person's own message; an agent's reply or step is read the same way), still told
/// by its bytes; one it never named, and one named that is not a picture, stay refused. A guest's device is never
/// shown one (`set.rs`, "a guest sees one computer's threads").
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn a_file_the_thread_named_outside_its_folders_shows() {
    let h = Harness::new().await;
    let (c, _snap, mut ev) = h.client().await;
    let repo = h.repo("proj");
    let outside = h.tmp.path().join("elsewhere");
    std::fs::create_dir_all(&outside).unwrap();
    let shot = outside.join("shot.png");
    std::fs::write(&shot, PNG).unwrap();
    std::fs::write(outside.join("other.png"), PNG).unwrap();
    std::fs::write(outside.join("key.png"), "-----BEGIN OPENSSH PRIVATE KEY-----").unwrap();
    std::fs::write(outside.join("gears.obj"), "v 0 0 0\nv 1 0 0\nv 0 1 0\nf 1 2 3\n").unwrap();
    let p = c
        .call::<ProjectAdd>(ProjectAddParams { path: repo.to_string_lossy().into_owned(), name: None })
        .await
        .unwrap()
        .project;
    let o = outside.to_string_lossy().into_owned();
    let text = format!("Look at {o}/shot.png and {o}/key.png and {o}/gears.obj");
    let tid = c.create_thread(create(Some(&p.id), Access::Auto, &text)).await.unwrap();
    ev.until_run_ends(&tid).await;
    let r = read(&c, &tid, &format!("{o}/shot.png")).await.unwrap();
    assert_eq!((r.mime.as_str(), r.total), ("image/png", PNG.len() as u64));
    assert_eq!(read(&c, &tid, &format!("{o}/gears.obj")).await.unwrap().mime, "model/obj");
    assert!(refused(read(&c, &tid, &format!("{o}/other.png")).await).contains("inside the thread"), "never named");
    assert!(refused(read(&c, &tid, &format!("{o}/key.png")).await).contains("not a picture"), "named, but not a picture");
    assert!(refused(read(&c, &tid, &format!("{o}/gone.png")).await).contains("no such file"));
    // Another thread that never named it is refused it.
    let other = c.create_thread(create(Some(&p.id), Access::Auto, "hello")).await.unwrap();
    ev.until_run_ends(&other).await;
    assert!(refused(read(&c, &other, &format!("{o}/shot.png")).await).contains("inside the thread"));
}

/// A visual's JSON is inside the reply text, which itself is stored as JSON.
/// A path with Windows separators (or quotes in a Unix name) has two layers of escaping.
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn a_visual_can_name_an_escaped_picture_in_its_own_thread() {
    let h = Harness::new().await;
    let (c, _, mut ev) = h.client().await;
    let folder = h.tmp.path().join("summary files");
    std::fs::create_dir_all(&folder).unwrap();
    let name = if cfg!(windows) { "report.png" } else { r#"report "final".png"# };
    let path = folder.join(name);
    std::fs::write(&path, PNG).unwrap();
    let visual = serde_json::json!({"type":"image","path":path});
    let text = format!("Final summary\n\n```lumen-visual\n{visual}\n```");
    let tid = c.create_thread(create(None, Access::Auto, &text)).await.unwrap();
    ev.until_run_ends(&tid).await;
    let file = read(&c, &tid, path.to_str().unwrap()).await.unwrap();
    assert_eq!(file.mime, "image/png");
    let other = c.create_thread(create(None, Access::Auto, "hello")).await.unwrap();
    ev.until_run_ends(&other).await;
    assert!(refused(read(&c, &other, path.to_str().unwrap()).await).contains("inside the thread"));
}
