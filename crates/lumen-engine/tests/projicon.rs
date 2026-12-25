//! Round 16, lane projicon (docs/reports/R16-PROJICON.md). Sam on her Windows PC, Settings → Projects, the project at
//! `B:\Steam\steamapps\common\DEMO`: "color and picture doesnt work for projects". Through the client, as the app
//! calls them: a colour (`project.update`) kept, told to every client at once and kept across a restart, a colour that
//! is not one refused with nothing changed; a picture (`project.iconSet`) from a folder outside the home folder with
//! spaces in its path, typed in the quotes Explorer's Copy as path gives, inside the folder by its absolute path and by
//! its own, and refused in words. On Windows also with a drive letter, backslashes, the drive letter in the other case
//! and forward slashes (`windows_paths`, which runs only there). No real agent is started.

mod common;

use common::*;
use lumen_client::Error;
use lumen_proto::*;

fn png(w: u32, h: u32) -> Vec<u8> {
    let mut out = Vec::new();
    image::RgbaImage::from_pixel(w, h, image::Rgba([30, 120, 200, 255]))
        .write_to(&mut std::io::Cursor::new(&mut out), image::ImageFormat::Png)
        .unwrap();
    out
}

fn refusal(e: Error) -> (ErrorCode, String) {
    match e {
        Error::Api { code, message } => (code, message),
        e => panic!("not a refusal: {e:?}"),
    }
}

/// Like `B:\Steam\steamapps\common\DEMO`: a folder outside the home folder, with a space on the way and no icon.
fn steam_folder(h: &Harness) -> std::path::PathBuf {
    let dir = h.tmp.path().join("Steam Library").join("steamapps").join("common").join("DEMO");
    std::fs::create_dir_all(&dir).unwrap();
    std::fs::write(dir.join("game.txt"), "not a picture\n").unwrap();
    dir
}

async fn add(c: &lumen_client::Client, dir: &std::path::Path) -> Project {
    c.call::<ProjectAdd>(ProjectAddParams { path: dir.to_string_lossy().into_owned(), name: None })
        .await
        .unwrap()
        .project
}

fn colour(id: impl Into<String>, c: &str) -> ProjectUpdateParams {
    ProjectUpdateParams { id: id.into(), name: None, color: Some(c.into()), order: None, repo: None }
}

fn set(id: &str, path: &str) -> ProjectIconSetParams {
    ProjectIconSetParams { id: id.into(), path: Some(path.into()), letter: None }
}

#[tokio::test(flavor = "multi_thread")]
async fn a_colour_is_kept_told_at_once_and_kept_across_a_restart() {
    let mut h = Harness::new().await;
    let (c, _snap, mut ev) = h.client().await;
    let p = add(&c, &steam_folder(&h)).await;
    let want = if p.color == "#7c3aed" { "#2563eb" } else { "#7c3aed" };
    ev.drain();
    c.call::<ProjectUpdate>(colour(p.id.clone(), want)).await.unwrap();
    // The project event carries it, so every client (lists, chips, New thread, the top line, a phone) redraws.
    let evs = ev.until(|e| matches!(e, Event::Project(x) if x.project.id == p.id && x.project.color == want)).await;
    assert!(!evs.is_empty());
    let snap = c.call::<lumen_proto::Sync>(Empty {}).await.unwrap();
    assert_eq!(snap.projects.iter().find(|x| x.id == p.id).unwrap().color, want);
    // Not a colour: refused in words, nothing changes.
    for bad in ["red", "#12345", "#gg0000", "7c3aed", ""] {
        let e = c.call::<ProjectUpdate>(colour(p.id.clone(), bad)).await.unwrap_err();
        assert_eq!(refusal(e), (ErrorCode::BadRequest, "color must be #rrggbb".into()), "{bad:?}");
    }
    // A project that isn't there says so.
    let e = c.call::<ProjectUpdate>(colour("p-nope", want)).await.unwrap_err();
    assert_eq!(refusal(e).0, ErrorCode::NotFound);
    // Kept across a restart.
    drop(c);
    h.shutdown().await;
    h.running = Some(lumen_engine::start(config(&h.home(), None), Some(0)).await.unwrap());
    let (_c, snap, _ev) = h.client().await;
    assert_eq!(snap.projects.iter().find(|x| x.id == p.id).unwrap().color, want);
}

#[tokio::test(flavor = "multi_thread")]
async fn a_picture_from_a_folder_with_spaces_in_quotes_inside_and_out_and_refusals_in_words() {
    let h = Harness::new().await;
    let (c, _snap, mut ev) = h.client().await;
    let dir = steam_folder(&h);
    let p = add(&c, &dir).await;
    let pics = h.tmp.path().join("My Pictures");
    std::fs::create_dir_all(&pics).unwrap();
    std::fs::write(pics.join("logo one.png"), png(160, 160)).unwrap();
    std::fs::write(pics.join("notes.txt"), "no\n").unwrap();
    let logo = pics.join("logo one.png").to_string_lossy().into_owned();

    // Outside the folder, as the system's picker gives it: its name only is told, and the event carries it.
    ev.drain();
    let r = c.call::<ProjectIconSet>(set(&p.id, &logo)).await.unwrap();
    let icon = r.project.icon.clone().unwrap();
    assert_eq!((icon.from, icon.name.as_str()), (IconFrom::Picked, "logo one.png"));
    ev.until(|e| matches!(e, Event::Project(x) if x.project.id == p.id && x.project.icon.as_ref() == Some(&icon)))
        .await;
    let got = c.call::<ProjectIconGet>(IdParams { id: p.id.clone() }).await.unwrap();
    assert_eq!((got.mime.as_str(), got.v.as_str()), ("image/png", icon.v.as_str()));

    // The same typed in quotes (Explorer's Copy as path), and in a shell's single quotes, with spaces round it.
    c.call::<ProjectIconSet>(ProjectIconSetParams { id: p.id.clone(), path: None, letter: Some(true) }).await.unwrap();
    for typed in [format!("\"{logo}\""), format!("  '{logo}' ")] {
        let r = c.call::<ProjectIconSet>(set(&p.id, &typed)).await.unwrap();
        assert_eq!(r.project.icon.as_ref().map(|i| i.name.as_str()), Some("logo one.png"), "{typed}");
        c.call::<ProjectIconSet>(ProjectIconSetParams { id: p.id.clone(), path: None, letter: Some(true) })
            .await
            .unwrap();
    }

    // Inside the folder, by its absolute path and by its own: told by its path there.
    std::fs::create_dir_all(dir.join("Art Work")).unwrap();
    std::fs::write(dir.join("Art Work").join("game icon.png"), png(64, 64)).unwrap();
    let abs = dir.join("Art Work").join("game icon.png").to_string_lossy().into_owned();
    let r = c.call::<ProjectIconSet>(set(&p.id, &abs)).await.unwrap();
    assert_eq!(r.project.icon.as_ref().map(|i| i.name.as_str()), Some("Art Work/game icon.png"));
    c.call::<ProjectIconSet>(ProjectIconSetParams { id: p.id.clone(), path: None, letter: Some(true) }).await.unwrap();
    let r = c.call::<ProjectIconSet>(set(&p.id, "Art Work/game icon.png")).await.unwrap();
    assert_eq!(r.project.icon.as_ref().map(|i| i.name.as_str()), Some("Art Work/game icon.png"));

    // Refused in words, and nothing changes.
    let before = r.project.icon.clone();
    for (path, says) in [
        (pics.join("notes.txt").to_string_lossy().into_owned(), "an icon is a PNG, ICO, SVG, JPEG or WebP file"),
        (pics.join("gone.png").to_string_lossy().into_owned(), "it can't be read"),
        ("no such.png".into(), "no such file in the project's folder"),
    ] {
        let (code, msg) = refusal(c.call::<ProjectIconSet>(set(&p.id, &path)).await.unwrap_err());
        assert_eq!(code, ErrorCode::BadRequest, "{path}");
        assert!(msg.starts_with(says), "{path}: {msg}");
    }
    let snap = c.call::<lumen_proto::Sync>(Empty {}).await.unwrap();
    assert_eq!(snap.projects.iter().find(|x| x.id == p.id).unwrap().icon, before);
}

#[test]
fn quotes_round_a_typed_path_go_and_quotes_inside_stay() {
    use lumen_engine::icons::unquote;
    assert_eq!(unquote(r#""B:\Steam\steamapps\common\DEMO\icon.png""#), r"B:\Steam\steamapps\common\DEMO\icon.png");
    assert_eq!(unquote("'/home/dev/My Pictures/logo.png'"), "/home/dev/My Pictures/logo.png");
    assert_eq!(unquote(r#"" C:\a b\c.png ""#), r"C:\a b\c.png");
    assert_eq!(unquote(r#"C:\it's "mine".png"#), r#"C:\it's "mine".png"#);
    assert_eq!(unquote(r#""C:\half.png"#), r#""C:\half.png"#);
    assert_eq!(unquote(r#""C:\mixed.png'"#), r#""C:\mixed.png'"#);
    assert_eq!(unquote("\""), "\"");
}

/// Windows as Sam's PC sees it: a drive letter and backslashes, as Explorer and the system's picker give them; the
/// drive letter in the other case; forward slashes. Runs only on Windows (the paths mean nothing elsewhere).
#[cfg(windows)]
#[tokio::test(flavor = "multi_thread")]
async fn windows_paths() {
    let h = Harness::new().await;
    let (c, _snap, _ev) = h.client().await;
    let dir = steam_folder(&h);
    let p = add(&c, &dir).await;
    assert!(p.path.contains('\\') && p.path.as_bytes()[1] == b':', "{}", p.path);
    std::fs::write(dir.join("icon.png"), png(48, 48)).unwrap();
    let pics = h.tmp.path().join("My Pictures");
    std::fs::create_dir_all(&pics).unwrap();
    std::fs::write(pics.join("logo one.png"), png(160, 160)).unwrap();
    let inside = dir.join("icon.png").to_string_lossy().into_owned();
    let outside = pics.join("logo one.png").to_string_lossy().into_owned();
    let other_case = |s: &str| {
        let mut b = s.as_bytes().to_vec();
        b[0] = if b[0].is_ascii_uppercase() { b[0].to_ascii_lowercase() } else { b[0].to_ascii_uppercase() };
        String::from_utf8(b).unwrap()
    };
    let letter = || ProjectIconSetParams { id: p.id.clone(), path: None, letter: Some(true) };
    for (typed, name) in [
        (inside.clone(), "icon.png"),
        (format!("\"{inside}\""), "icon.png"),
        (other_case(&inside), "icon.png"),
        (inside.replace('\\', "/"), "icon.png"),
        ("icon.png".into(), "icon.png"),
        (outside.clone(), "logo one.png"),
        (format!("\"{outside}\""), "logo one.png"),
        (other_case(&outside), "logo one.png"),
        (outside.replace('\\', "/"), "logo one.png"),
    ] {
        let r = c.call::<ProjectIconSet>(set(&p.id, &typed)).await.unwrap_or_else(|e| panic!("{typed}: {e:?}"));
        assert_eq!(r.project.icon.as_ref().map(|i| i.name.as_str()), Some(name), "{typed}");
        c.call::<ProjectIconSet>(letter()).await.unwrap();
    }
    // A colour on a project whose path has a drive letter is a colour like any other.
    c.call::<ProjectUpdate>(colour(p.id.clone(), "#be185d")).await.unwrap();
    let snap = c.call::<lumen_proto::Sync>(Empty {}).await.unwrap();
    assert_eq!(snap.projects.iter().find(|x| x.id == p.id).unwrap().color, "#be185d");
}
