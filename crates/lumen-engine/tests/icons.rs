//! A project's icon and a bot told from an agent (docs/ICONS.md), through the client: found in the usual places in
//! their order, made again as a small PNG, an SVG kept as it is; refused when it is a link out of the folder, too
//! big, not a picture, or HTML named `.svg` with a script; picked, the letter, found again, kept across a restart and
//! gone with its project; read by a paired device, which may pick only inside the folder. No real agent is started.

mod common;

use std::time::Duration;

use common::*;
use lumen_client::{Client, Error, Options, PairLink};
use lumen_proto::*;

fn code(e: &Error) -> Option<ErrorCode> {
    match e {
        Error::Api { code, .. } => Some(*code),
        _ => None,
    }
}

const SVG: &str = r##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24"><rect width="24" height="24" fill="#0f6b5f"/></svg>"##;

fn png(w: u32, h: u32) -> Vec<u8> {
    let mut out = Vec::new();
    image::RgbaImage::from_pixel(w, h, image::Rgba([200, 80, 30, 255]))
        .write_to(&mut std::io::Cursor::new(&mut out), image::ImageFormat::Png)
        .unwrap();
    out
}

fn jpeg(w: u32, h: u32) -> Vec<u8> {
    let mut out = Vec::new();
    image::RgbImage::from_pixel(w, h, image::Rgb([20, 80, 200]))
        .write_to(&mut std::io::Cursor::new(&mut out), image::ImageFormat::Jpeg)
        .unwrap();
    out
}

fn put(dir: &std::path::Path, rel: &str, bytes: &[u8]) {
    let p = dir.join(rel);
    std::fs::create_dir_all(p.parent().unwrap()).unwrap();
    std::fs::write(p, bytes).unwrap();
}

async fn add(c: &Client, dir: &std::path::Path) -> Project {
    c.call::<ProjectAdd>(ProjectAddParams { path: dir.to_string_lossy().into_owned(), name: None })
        .await
        .unwrap()
        .project
}

/// The project as the next `project` event that settles its icon gives it: the icon found, or none after the look.
async fn settled(c: &Client, pid: &str) -> Project {
    // The look runs off the engine's threads; poll the snapshot until it has had time, then read.
    for _ in 0..100 {
        let snap = c.call::<lumen_proto::Sync>(Empty {}).await.unwrap();
        let p = snap.projects.into_iter().find(|p| p.id == pid).unwrap();
        if p.icon.is_some() {
            return p;
        }
        tokio::time::sleep(Duration::from_millis(30)).await;
    }
    c.call::<lumen_proto::Sync>(Empty {}).await.unwrap().projects.into_iter().find(|p| p.id == pid).unwrap()
}

fn b64(s: &str) -> Vec<u8> {
    lumen_engine::util::b64_decode(s).unwrap()
}

#[tokio::test(flavor = "multi_thread")]
async fn the_first_usual_place_wins_and_is_made_again_small() {
    let h = Harness::new().await;
    let (c, snap, _ev) = h.client().await;
    assert!(snap.engine.features.iter().any(|f| f == FEATURE_PROJECT_ICONS));
    // public/favicon.svg and a big logo.png: logo.png comes first in the list.
    let dir = h.repo("web");
    put(&dir, "public/favicon.svg", SVG.as_bytes());
    put(&dir, "logo.png", &png(512, 256));
    let p = add(&c, &dir).await;
    let p = settled(&c, &p.id).await;
    let icon = p.icon.clone().expect("an icon found");
    assert_eq!(icon.from, IconFrom::Found);
    assert_eq!(icon.name, "logo.png");
    assert_eq!(icon.v.len(), 12);
    let r = c.call::<ProjectIconGet>(IdParams { id: p.id.clone() }).await.unwrap();
    assert_eq!(r.mime, "image/png");
    assert_eq!(r.v, icon.v);
    let img = image::load_from_memory(&b64(&r.data)).unwrap();
    assert_eq!((img.width(), img.height()), (96, 48));

    // Without the logo, the favicon: an SVG kept byte for byte.
    let dir2 = h.repo("web2");
    put(&dir2, "public/favicon.svg", SVG.as_bytes());
    let p2 = settled(&c, &add(&c, &dir2).await.id).await;
    assert_eq!(p2.icon.as_ref().unwrap().name, "public/favicon.svg");
    let r2 = c.call::<ProjectIconGet>(IdParams { id: p2.id.clone() }).await.unwrap();
    assert_eq!((r2.mime.as_str(), b64(&r2.data)), ("image/svg+xml", SVG.as_bytes().to_vec()));

    // A JPEG under a .png name: the bytes decide, and what is served is a PNG.
    let dir3 = h.repo("photo");
    put(&dir3, "icon.png", &jpeg(64, 64));
    let p3 = settled(&c, &add(&c, &dir3).await.id).await;
    assert_eq!(c.call::<ProjectIconGet>(IdParams { id: p3.id }).await.unwrap().mime, "image/png");

    // None: the letter, and project.icon says not-found.
    let dir4 = h.repo("plain");
    let p4 = add(&c, &dir4).await;
    tokio::time::sleep(Duration::from_millis(300)).await;
    let p4 = settled(&c, &p4.id).await;
    assert!(p4.icon.is_none());
    let e = c.call::<ProjectIconGet>(IdParams { id: p4.id }).await.unwrap_err();
    assert_eq!(code(&e), Some(ErrorCode::NotFound));
}

#[tokio::test(flavor = "multi_thread")]
async fn refusals_are_skipped_and_harmless() {
    let h = Harness::new().await;
    let (c, _snap, _ev) = h.client().await;
    let dir = h.repo("refused");
    // An HTML file named .svg, with a script: refused.
    put(&dir, "icon.svg", b"<!doctype html><html><body><script>fetch('http://example.invalid')</script></body></html>");
    // An SVG with a script or a handler: refused.
    put(
        &dir,
        "logo.svg",
        br#"<svg xmlns="http://www.w3.org/2000/svg" onload="alert(1)"><script>alert(2)</script></svg>"#,
    );
    // HTML named .png: not a picture.
    put(&dir, "icon.png", b"<html><script>alert(1)</script></html>");
    // Too big: 1.1 MB of a PNG's header and nothing.
    let mut big = b"\x89PNG\r\n\x1a\n".to_vec();
    big.resize(1_150_000, 0);
    put(&dir, "favicon.png", &big);
    // A broken PNG.
    put(&dir, "public/favicon.png", b"\x89PNG\r\n\x1a\nnot really");
    // The last place that holds a good one: it is the one taken.
    put(&dir, "src-tauri/icons/128x128.png", &png(128, 128));
    #[cfg(unix)]
    {
        // A link out of the folder, as a file and as a folder: never followed.
        let outside = h.tmp.path().join("outside");
        put(&outside, "real.svg", SVG.as_bytes());
        std::os::unix::fs::symlink(outside.join("real.svg"), dir.join("favicon.svg")).unwrap();
        std::os::unix::fs::symlink(&outside, dir.join("static")).unwrap();
        put(&outside, "favicon.svg", SVG.as_bytes());
    }
    let p = settled(&c, &add(&c, &dir).await.id).await;
    assert_eq!(p.icon.as_ref().expect("the good one").name, "src-tauri/icons/128x128.png");

    // Picking any of the refused ones says why and changes nothing.
    for (path, why) in [
        ("icon.svg", "SVG"),
        ("logo.svg", "may not hold"),
        ("icon.png", "not a PNG"),
        ("favicon.png", "at most"),
        ("README.md", "PNG, ICO, SVG"),
    ] {
        let e = c
            .call::<ProjectIconSet>(ProjectIconSetParams { id: p.id.clone(), path: Some(path.into()), letter: None })
            .await
            .unwrap_err();
        assert_eq!(code(&e), Some(ErrorCode::BadRequest), "{path}");
        assert!(e.to_string().contains(why), "{path}: {e}");
    }
    #[cfg(unix)]
    {
        let e = c
            .call::<ProjectIconSet>(ProjectIconSetParams {
                id: p.id.clone(),
                path: Some("favicon.svg".into()),
                letter: None,
            })
            .await
            .unwrap_err();
        assert_eq!(code(&e), Some(ErrorCode::BadRequest), "a link inside the folder is no file of it");
    }
    let now = c.call::<lumen_proto::Sync>(Empty {}).await.unwrap().projects.into_iter().find(|x| x.id == p.id).unwrap();
    assert_eq!(now.icon, p.icon);
}

#[tokio::test(flavor = "multi_thread")]
async fn picked_letter_and_found_again_survive_a_restart() {
    let mut h = Harness::new().await;
    let (c, _snap, _ev) = h.client().await;
    let dir = h.repo("pick");
    put(&dir, "public/favicon.svg", SVG.as_bytes());
    let p = settled(&c, &add(&c, &dir).await.id).await;
    let found = p.icon.clone().unwrap();
    // A file elsewhere on this computer: its name only is told.
    let elsewhere = h.tmp.path().join("Pictures");
    put(&elsewhere, "my-logo.png", &png(40, 40));
    let r = c
        .call::<ProjectIconSet>(ProjectIconSetParams {
            id: p.id.clone(),
            path: Some(elsewhere.join("my-logo.png").to_string_lossy().into_owned()),
            letter: None,
        })
        .await
        .unwrap();
    let picked = r.project.icon.clone().unwrap();
    assert_eq!((picked.from, picked.name.as_str()), (IconFrom::Picked, "my-logo.png"));
    assert_ne!(picked.v, found.v);
    // The letter: no icon, and the file is gone.
    let r = c
        .call::<ProjectIconSet>(ProjectIconSetParams { id: p.id.clone(), path: None, letter: Some(true) })
        .await
        .unwrap();
    assert!(r.project.icon.is_none() && r.project.icon_letter);
    assert!(!h.home().join("icons").join(format!("{}.png", p.id)).exists());
    assert!(!h.home().join("icons").join(format!("{}.svg", p.id)).exists());
    // Kept across a restart: still the letter, not found again.
    drop(c);
    h.shutdown().await;
    h.running = Some(lumen_engine::start(config(&h.home(), None), Some(0)).await.unwrap());
    let (c, snap, _ev) = h.client().await;
    tokio::time::sleep(Duration::from_millis(300)).await;
    let p2 = snap.projects.iter().find(|x| x.id == p.id).unwrap();
    assert!(p2.icon.is_none() && p2.icon_letter);
    // Found again.
    let r =
        c.call::<ProjectIconSet>(ProjectIconSetParams { id: p.id.clone(), path: None, letter: None }).await.unwrap();
    assert_eq!(r.project.icon.as_ref().unwrap(), &found);
    assert!(!r.project.icon_letter);
    // After a restart the found icon is the same one, and its bytes are there.
    drop(c);
    h.shutdown().await;
    h.running = Some(lumen_engine::start(config(&h.home(), None), Some(0)).await.unwrap());
    let (c, snap, _ev) = h.client().await;
    assert_eq!(snap.projects.iter().find(|x| x.id == p.id).unwrap().icon.as_ref(), Some(&found));
    assert_eq!(c.call::<ProjectIconGet>(IdParams { id: p.id.clone() }).await.unwrap().v, found.v);
    // Removed with its project.
    c.call::<ProjectRemove>(IdParams { id: p.id.clone() }).await.unwrap();
    assert!(!h.home().join("icons").join(format!("{}.svg", p.id)).exists());
}

#[tokio::test(flavor = "multi_thread")]
async fn a_device_of_the_set_reads_icons_and_picks_any_file_and_a_guest_none() {
    let tmp = TempDir::new("icons-remote");
    let mut cfg = config(&tmp.path().join("home"), None);
    cfg.remote_bind = std::net::IpAddr::V4(std::net::Ipv4Addr::LOCALHOST);
    cfg.remote_port = Some(0);
    let running = lumen_engine::start(cfg, Some(0)).await.unwrap();
    let h = Harness { tmp, running: Some(running) };
    let (local, _snap, _ev) = h.client().await;
    let dir = h.repo("phone");
    put(&dir, "public/favicon.svg", SVG.as_bytes());
    put(&dir, "assets/logo.png", &png(30, 30));
    let p = settled(&local, &add(&local, &dir).await.id).await;
    let outside = h.tmp.path().join("elsewhere");
    put(&outside, "x.png", &png(20, 20));

    // SET.md: a device of the set may pick any file on the computer, as the computer may; a guest changes no project.
    let st = local.call::<RemotePairStart>(Empty {}).await.unwrap();
    let mut link = PairLink::parse(&st.pairing.as_ref().unwrap().link).unwrap();
    link.addresses = vec![format!("127.0.0.1:{}", st.port.unwrap())];
    let opts = Options {
        client_name: "phone".into(),
        retry_first: Duration::from_millis(100),
        retry_most: Duration::from_millis(400),
        ..Options::default()
    };
    let dev = DeviceHello { name: "Fold".into(), os: DeviceOs::Android };
    let (phone, _paired, _s, _rx) = Client::pair_with(link, dev, opts).await.unwrap();

    let r = phone.call::<ProjectIconGet>(IdParams { id: p.id.clone() }).await.unwrap();
    assert_eq!(r.mime, "image/svg+xml");
    let e = phone
        .call::<ProjectIconSet>(ProjectIconSetParams {
            id: p.id.clone(),
            path: Some(outside.join("x.png").to_string_lossy().into_owned()),
            letter: None,
        })
        .await
        .unwrap();
    assert_eq!(e.project.icon.as_ref().unwrap().name, "x.png");
    let r = phone
        .call::<ProjectIconSet>(ProjectIconSetParams {
            id: p.id.clone(),
            path: Some("assets/logo.png".into()),
            letter: None,
        })
        .await
        .unwrap();
    assert_eq!(r.project.icon.as_ref().unwrap().name, "assets/logo.png");
    assert_eq!(r.project.icon.as_ref().unwrap().from, IconFrom::Picked);
    // An absolute path inside the folder is told by its path there.
    let r = phone
        .call::<ProjectIconSet>(ProjectIconSetParams {
            id: p.id.clone(),
            path: Some(dir.join("public/favicon.svg").to_string_lossy().into_owned()),
            letter: None,
        })
        .await
        .unwrap();
    assert_eq!(r.project.icon.as_ref().unwrap().name, "public/favicon.svg");
    // A guest has no project access, including icons.
    let st = local.call::<RemotePairGuest>(Default::default()).await.unwrap();
    let mut link = PairLink::parse(&st.pairing.as_ref().unwrap().link).unwrap();
    link.addresses = vec![format!("127.0.0.1:{}", st.port.unwrap())];
    let dev = DeviceHello { name: "A friend's phone".into(), os: DeviceOs::Android };
    let (guest, _paired, _s, _rx) =
        Client::pair_with(link, dev, Options { client_name: "phone".into(), ..Options::default() }).await.unwrap();
    let e = guest.call::<ProjectIconGet>(IdParams { id: p.id.clone() }).await.unwrap_err();
    assert_eq!(code(&e), Some(ErrorCode::Unauthorized));
    let e = guest
        .call::<ProjectIconSet>(ProjectIconSetParams {
            id: p.id.clone(),
            path: Some("assets/logo.png".into()),
            letter: None,
        })
        .await
        .unwrap_err();
    assert_eq!(code(&e), Some(ErrorCode::Unauthorized));
}

#[tokio::test(flavor = "multi_thread")]
async fn a_bot_is_told_from_an_agent() {
    let tmp = TempDir::new("bots");
    let home = tmp.path().join("home");
    std::fs::create_dir_all(&home).unwrap();
    std::fs::write(
        home.join("acp-agents.json"),
        r#"[{"id":"lumi","name":"Lumi","command":"no-such-lumi","bot":true},{"id":"goose","name":"Goose","command":"no-such-goose"}]"#,
    )
    .unwrap();
    let running = lumen_engine::start(config(&home, None), Some(0)).await.unwrap();
    let h = Harness { tmp, running: Some(running) };
    let (c, _snap, mut ev) = h.client().await;
    let agents = c.call::<lumen_proto::Sync>(Empty {}).await.unwrap().agents;
    let by = |id: &str| agents.iter().find(|a| a.id == id).cloned().unwrap();
    assert!(by("acp:lumi").bot);
    assert!(!by("acp:goose").bot);
    assert!(!by("fake").bot);
    // On the wire an agent says nothing; a bot says bot: true.
    let wire = serde_json::to_value(by("acp:goose")).unwrap();
    assert!(wire.get("bot").is_none());
    assert_eq!(serde_json::to_value(by("acp:lumi")).unwrap()["bot"], true);
    // Settings lists it so, and acp.put turns it on and off; left out keeps what the entry had.
    let s = c.call::<SettingsGet>(Empty {}).await.unwrap();
    assert!(s.acp.unwrap().iter().any(|a| a.id == "lumi" && a.bot));
    let r = c
        .call::<AcpPut>(AcpPutParams {
            id: "goose".into(),
            command: "no-such-goose".into(),
            bot: Some(true),
            ..Default::default()
        })
        .await
        .unwrap();
    assert!(r.agent.bot);
    let r = c
        .call::<AcpPut>(AcpPutParams { id: "goose".into(), command: "no-such-goose".into(), ..Default::default() })
        .await
        .unwrap();
    assert!(r.agent.bot, "left out keeps it");
    let r = c
        .call::<AcpPut>(AcpPutParams {
            id: "goose".into(),
            command: "no-such-goose".into(),
            bot: Some(false),
            ..Default::default()
        })
        .await
        .unwrap();
    assert!(!r.agent.bot);
    let text = std::fs::read_to_string(h.home().join("acp-agents.json")).unwrap();
    assert!(text.contains("\"bot\": true") || text.contains("\"bot\":true"), "lumi keeps its mark: {text}");
    ev.drain();
}
