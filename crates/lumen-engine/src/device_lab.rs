//! Member-only device preview. Pull one frame at a time, with no persistent port or screen recording.
use crate::{
    engine::{ApiError, ApiResult, Engine},
    util::b64_encode,
};
use serde_json::{Value, json};
use std::{path::PathBuf, process::Stdio, time::Duration};
use tokio::{io::AsyncReadExt, process::Command, time::timeout};
#[derive(serde::Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct DeviceOp {
    action: String,
    target: Option<String>,
    points: Option<Vec<u32>>,
    apk: Option<String>,
}
fn valid_id(s: &str) -> bool {
    !s.is_empty()
        && s.len() <= 150
        && !s.starts_with('-')
        && s.bytes().all(|b| b.is_ascii_alphanumeric() || b".:_-".contains(&b))
}
fn adb(engine: &Engine) -> Option<PathBuf> {
    engine.search.find("adb").or_else(|| {
        ["ANDROID_HOME", "ANDROID_SDK_ROOT"]
            .iter()
            .filter_map(std::env::var_os)
            .map(|s| PathBuf::from(s).join("platform-tools").join(if cfg!(windows) { "adb.exe" } else { "adb" }))
            .find(|p| p.is_absolute() && p.is_file())
    })
}
async fn run(mut c: Command, seconds: u64) -> ApiResult<Vec<u8>> {
    timeout(Duration::from_secs(seconds), async move {
        let mut child = c
            .stdin(Stdio::null())
            .stderr(Stdio::null())
            .stdout(Stdio::piped())
            .kill_on_drop(true)
            .spawn()
            .map_err(|_| ApiError::bad("Could not start device tools"))?;
        let mut out = Vec::new();
        let limit = 24 * 1024 * 1024;
        child
            .stdout
            .take()
            .unwrap()
            .take(limit)
            .read_to_end(&mut out)
            .await
            .map_err(|_| ApiError::bad("Device disconnected"))?;
        if out.len() as u64 >= limit {
            return Err(ApiError::bad("Frame too large"));
        }
        if !child.wait().await.is_ok_and(|s| s.success()) {
            return Err(ApiError::bad("Device command failed. Check the connection and device permissions."));
        }
        Ok(out)
    })
    .await
    .map_err(|_| ApiError::bad("Device did not respond"))?
}
fn frame(bytes: Vec<u8>) -> ApiResult<Value> {
    let err = || ApiError::bad("Could not decode device image");
    let mut reader = image::ImageReader::new(std::io::Cursor::new(bytes)).with_guessed_format().map_err(|_| err())?;
    let mut lim = image::Limits::default();
    lim.max_image_height = Some(8192);
    lim.max_image_width = Some(8192);
    lim.max_alloc = Some(128 * 1024 * 1024);
    reader.limits(lim);
    let im = reader.decode().map_err(|_| err())?;
    let (width, height) = (im.width(), im.height());
    let im = if width.max(height) > 1440 { im.thumbnail(1440, 1440) } else { im };
    let mut jpeg = Vec::new();
    image::codecs::jpeg::JpegEncoder::new_with_quality(&mut jpeg, 82).encode_image(&im.to_rgb8()).map_err(|_| err())?;
    Ok(json!({"width":width,"height":height,"jpeg":b64_encode(&jpeg)}))
}
static CAPACITY: tokio::sync::Semaphore = tokio::sync::Semaphore::const_new(2);
impl Engine {
    pub(crate) async fn device_lab(&self, p: DeviceOp) -> ApiResult<Value> {
        let _permit = CAPACITY.try_acquire().map_err(|_| ApiError::bad("Device busy"))?;
        let android = adb(self);
        let apple = cfg!(target_os = "macos") && std::path::Path::new("/usr/bin/xcrun").exists();
        let idb = self.search.find("idb");
        if p.action == "list" {
            let mut devices = vec![];
            let mut tools = vec![];
            if let Some(path) = android {
                let mut cmd = Command::new(path);
                cmd.arg("devices");
                if let Ok(b) = run(cmd, 8).await {
                    tools.push("Android");
                    for line in String::from_utf8_lossy(&b).lines() {
                        if let Some((id, "device")) = line.split_once('\t')
                            && valid_id(id)
                        {
                            devices.push(json!({"target":format!("android:{id}"),"name":format!("Android · {id}"),"control":true}));
                        }
                    }
                }
            }
            if apple {
                let mut cmd = Command::new("/usr/bin/xcrun");
                cmd.args(["simctl", "list", "devices", "booted", "--json"]);
                if let Ok(b) = run(cmd, 10).await
                    && let Ok(data) = serde_json::from_slice::<Value>(&b)
                    && let Some(groups) = data["devices"].as_object()
                {
                    tools.push("iOS");
                    for item in groups.values().filter_map(Value::as_array).flatten() {
                        if let Some(id) = item["udid"].as_str()
                            && valid_id(id)
                            && item["state"] == "Booted"
                        {
                            devices.push(json!({"target":format!("ios:{id}"),"name":item["name"].as_str().unwrap_or("iOS Simulator"),"control":idb.is_some()}));
                        }
                    }
                }
            }
            return Ok(json!({"devices":devices,"tools":tools}));
        }
        let (platform, id) = p
            .target
            .as_deref()
            .and_then(|s| s.split_once(':'))
            .filter(|(_, id)| valid_id(id))
            .ok_or_else(|| ApiError::bad("Select a device"))?;
        let ios = platform == "ios" && apple;
        let mut cmd = if ios {
            let mut c = Command::new("/usr/bin/xcrun");
            c.args(["simctl", "io", id]);
            c
        } else if platform == "android" {
            let mut c = Command::new(android.ok_or_else(|| ApiError::bad("Android platform tools missing"))?);
            c.args(["-s", id]);
            c
        } else {
            return Err(ApiError::bad("Unsupported platform"));
        };
        let xy = p.points.unwrap_or_default();
        if xy.iter().any(|&n| n > 8192) {
            return Err(ApiError::bad("Point out of range"));
        }
        match p.action.as_str() {
            "frame" => {
                if ios {
                    cmd.args(["screenshot", "--type=jpeg", "-"]);
                } else {
                    cmd.args(["exec-out", "screencap", "-p"]);
                }
                let data = run(cmd, 10).await?;
                return tokio::task::spawn_blocking(move || frame(data))
                    .await
                    .map_err(|_| ApiError::bad("Frame interrupted"))?;
            }
            "tap" | "swipe" if xy.len() == if p.action == "tap" { 2 } else { 4 } => {
                if ios {
                    cmd = Command::new(idb.ok_or_else(|| ApiError::bad("Install idb for simulator input"))?);
                    cmd.args(["ui", &p.action, "--udid", id]);
                } else {
                    cmd.args(["shell", "input", &p.action]);
                }
                cmd.args(xy.iter().map(u32::to_string));
            }
            "back" if !ios => {
                cmd.args(["shell", "input", "keyevent", "4"]);
            }
            "rotate" if !ios && xy.len() == 1 && xy[0] <= 3 => {
                cmd.args(["shell", "cmd", "window", "user-rotation", "lock", &xy[0].to_string()]);
            }
            "auto" if !ios => {
                cmd.args(["shell", "cmd", "window", "user-rotation", "free"]);
            }
            "install" if !ios => {
                let ids = vec![p.apk.ok_or_else(|| ApiError::bad("Select an APK"))?];
                let files = self.resolve_attachments(Some(&ids)).await?;
                let apk = files
                    .first()
                    .filter(|f| f.name.to_ascii_lowercase().ends_with(".apk"))
                    .ok_or_else(|| ApiError::bad("Expected an APK"))?;
                cmd.arg("install").arg(self.attachment_path(apk));
                let log = run(cmd, 90).await?;
                if !String::from_utf8_lossy(&log).lines().any(|s| s.trim() == "Success") {
                    return Err(ApiError::bad("APK installation failed"));
                }
                return Ok(json!({}));
            }
            _ => return Err(ApiError::bad("Unsupported device action")),
        }
        run(cmd, 6).await?;
        Ok(json!({}))
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn bounded_frames() {
        assert!(valid_id("emulator-5554") && valid_id("192.168.1.2:5555"));
        for bad in ["", "-a", "xyz;echo", "a b", "path/file"] {
            assert!(!valid_id(bad));
        }
        assert!(frame(vec![0; 10]).is_err());
        let mut data = std::io::Cursor::new(Vec::new());
        image::DynamicImage::new_rgba8(100, 190).write_to(&mut data, image::ImageFormat::Png).unwrap();
        let out = frame(data.into_inner()).unwrap();
        assert_eq!(out["width"], 100);
        assert_eq!(out["height"], 190);
        assert!(out["jpeg"].as_str().unwrap().starts_with("/9j/"));
    }
}
