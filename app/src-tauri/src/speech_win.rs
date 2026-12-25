//! Windows' own speech recognition on the device (round 9, lane voice): SAPI's in-process recogniser with its
//! dictation grammar, the desktop recogniser Windows installs with a speech language (today's Lumen used the same
//! recogniser through System.Speech and PowerShell). It hears the default microphone and never uses a server. One
//! hearing at a time, on a thread of its own; its words go to the page as they come (hypotheses as `part`,
//! recognitions as `final`), with the microphone's level.

use std::sync::{
    Arc, Mutex,
    atomic::{AtomicU8, Ordering},
};

use windows::{
    Win32::{
        Media::Speech::*,
        System::Com::{CLSCTX_ALL, COINIT_MULTITHREADED, CoCreateInstance, CoInitializeEx, CoTaskMemFree, CoUninitialize},
    },
    core::{IUnknown, Interface, PCWSTR, PWSTR},
};

use super::{Heard, Main, Tell};

const RUN: u8 = 0;
const STOP: u8 = 1;
const CANCEL: u8 = 2;

/// The hearing now: how it is asked to end.
static NOW: Mutex<Option<Arc<AtomicU8>>> = Mutex::new(None);

/// SAPI's Language attribute: the language's LCID in hex, for the languages Windows ships desktop recognisers for.
fn lcid(lang: &str) -> Option<&'static str> {
    let l = lang.to_ascii_lowercase();
    Some(match l.as_str() {
        "en-us" | "en" => "409",
        "en-gb" => "809",
        "de-de" | "de" => "407",
        "fr-fr" | "fr" => "40c",
        "es-es" | "es" => "c0a",
        "ja-jp" | "ja" => "411",
        "zh-cn" | "zh" => "804",
        "zh-tw" => "404",
        _ => return None,
    })
}

fn wide(s: &str) -> Vec<u16> {
    s.encode_utf16().chain(Some(0)).collect()
}

/// This language's recogniser, or any when the language is not one SAPI names.
unsafe fn recogniser(lang: &str) -> windows::core::Result<Option<ISpObjectToken>> {
    unsafe {
        let cat: ISpObjectTokenCategory = CoCreateInstance(&SpObjectTokenCategory, None::<&IUnknown>, CLSCTX_ALL)?;
        cat.SetId(SPCAT_RECOGNIZERS, false)?;
        let want = lcid(lang).map(|x| wide(&format!("Language={x}")));
        let req = want.as_ref().map_or(PCWSTR::null(), |w| PCWSTR(w.as_ptr()));
        let list = cat.EnumTokens(req, PCWSTR::null())?;
        let mut n = 0u32;
        list.GetCount(&mut n)?;
        if n == 0 {
            return Ok(None);
        }
        Ok(Some(list.Item(0)?))
    }
}

pub fn caps(lang: &str) -> &'static str {
    // Read on a thread of its own, so the COM apartment of the caller is never touched.
    let lang = lang.to_string();
    std::thread::spawn(move || unsafe {
        if CoInitializeEx(None, COINIT_MULTITHREADED).is_err() {
            return "none";
        }
        let r = match recogniser(&lang) {
            Ok(Some(_)) => "yes",
            _ => "none",
        };
        CoUninitialize();
        r
    })
    .join()
    .unwrap_or("none")
}

/// `_hints` (r23-dictionary) are not given to SAPI: its dictation takes added words only into her account's own
/// lexicon, which every app shares and which outlives the hearing (speech.rs says more).
pub fn listen(lang: &str, _hints: Vec<String>, tell: Tell, _main: Main) -> Result<(), &'static str> {
    let ask = Arc::new(AtomicU8::new(RUN));
    *NOW.lock().unwrap_or_else(|e| e.into_inner()) = Some(ask.clone());
    let lang = lang.to_string();
    let (ready_tx, ready_rx) = std::sync::mpsc::channel::<Result<(), &'static str>>();
    std::thread::spawn(move || unsafe {
        if CoInitializeEx(None, COINIT_MULTITHREADED).is_err() {
            let _ = ready_tx.send(Err("failed"));
            return;
        }
        let r = hear(&lang, &ask, &tell, &ready_tx);
        CoUninitialize();
        match r {
            Ok(()) => tell(Heard::End { why: None }),
            Err(why) => {
                // Not started: the page hears it as the command's answer. Started and then lost: as its end.
                if ready_tx.send(Err(why)).is_err() {
                    tell(Heard::End { why: Some(why) });
                }
            }
        }
    });
    ready_rx.recv().unwrap_or(Err("failed"))
}

/// The hearing itself, on its thread: until it is asked to stop (then the last words) or to cancel.
unsafe fn hear(lang: &str, ask: &AtomicU8, tell: &Tell, ready: &std::sync::mpsc::Sender<Result<(), &'static str>>) -> Result<(), &'static str> {
    unsafe {
        let token = recogniser(lang).map_err(|_| "none")?.ok_or("none")?;
        let reco: ISpRecognizer = CoCreateInstance(&SpInprocRecognizer, None::<&IUnknown>, CLSCTX_ALL).map_err(|_| "none")?;
        reco.SetRecognizer(&token).map_err(|_| "none")?;
        // The default microphone (SpMMAudioIn with no device named is the system's default).
        let mic: IUnknown = CoCreateInstance(&SpMMAudioIn, None::<&IUnknown>, CLSCTX_ALL).map_err(|_| "no-mic")?;
        reco.SetInput(&mic, true).map_err(|_| "no-mic")?;
        let ctx = reco.CreateRecoContext().map_err(|_| "failed")?;
        ctx.SetNotifyWin32Event().map_err(|_| "failed")?;
        // SAPI asks that its two check bits be set with any interest.
        let check: u64 = (1 << 30) | (1 << 33);
        let bit = |e: SPEVENTENUM| 1u64 << e.0;
        let want = bit(SPEI_HYPOTHESIS) | bit(SPEI_RECOGNITION) | bit(SPEI_SR_AUDIO_LEVEL) | bit(SPEI_END_SR_STREAM) | check;
        ctx.SetInterest(want, want).map_err(|_| "failed")?;
        let g = ctx.CreateGrammar(0).map_err(|_| "failed")?;
        g.LoadDictation(PCWSTR::null(), SPLO_STATIC).map_err(|_| "none")?;
        // The microphone opens here: refused by Windows' privacy settings, or none.
        g.SetDictationState(SPRS_ACTIVE).map_err(|_| "no-mic")?;
        reco.SetRecoState(SPRST_ACTIVE).map_err(|_| "no-mic")?;
        let _ = ready.send(Ok(()));
        let mut stopping_since: Option<std::time::Instant> = None;
        let mut last_level = std::time::Instant::now();
        loop {
            match ask.load(Ordering::Relaxed) {
                CANCEL => break,
                STOP if stopping_since.is_none() => {
                    let _ = g.SetDictationState(SPRS_INACTIVE);
                    stopping_since = Some(std::time::Instant::now());
                }
                _ => {}
            }
            // After a stop, the last words have a moment to come.
            if stopping_since.is_some_and(|t| t.elapsed() > std::time::Duration::from_millis(1500)) {
                break;
            }
            let _ = ctx.WaitForNotifyEvent(100);
            loop {
                let mut ev = SPEVENT::default();
                let mut got = 0u32;
                if ctx.GetEvents(1, &mut ev, &mut got).is_err() || got == 0 {
                    break;
                }
                let id = ev._bitfield & 0xffff;
                let kind = (ev._bitfield >> 16) & 0xffff;
                // An object in lParam is ours to release: taken, it is released when dropped.
                let result = (kind == SPET_LPARAM_IS_OBJECT.0 && ev.lParam.0 != 0).then(|| IUnknown::from_raw(ev.lParam.0 as *mut _)).and_then(|u| u.cast::<ISpRecoResult>().ok());
                if id == SPEI_HYPOTHESIS.0 || id == SPEI_RECOGNITION.0 {
                    let Some(r) = result else { continue };
                    let mut pw = PWSTR::null();
                    if r.GetText(0, u32::MAX, true, &mut pw, None).is_ok() && !pw.is_null() {
                        let text = pw.to_string().unwrap_or_default();
                        CoTaskMemFree(Some(pw.0 as *const _));
                        if ask.load(Ordering::Relaxed) == CANCEL {
                            break;
                        }
                        tell(if id == SPEI_RECOGNITION.0 { Heard::Final { text } } else { Heard::Part { text } });
                        if id == SPEI_RECOGNITION.0 && stopping_since.is_some() {
                            stopping_since = Some(std::time::Instant::now() - std::time::Duration::from_millis(1400));
                        }
                    }
                } else if id == SPEI_SR_AUDIO_LEVEL.0 && last_level.elapsed() > std::time::Duration::from_millis(80) {
                    last_level = std::time::Instant::now();
                    tell(Heard::Level { n: (ev.wParam.0 as f32 / 100.0).clamp(0.0, 1.0) });
                } else if id == SPEI_END_SR_STREAM.0 && stopping_since.is_none() {
                    // The microphone went away.
                    return Err("no-mic");
                }
            }
        }
        let _ = g.SetDictationState(SPRS_INACTIVE);
        let _ = reco.SetRecoState(SPRST_INACTIVE);
        Ok(())
    }
}

pub fn stop() {
    if let Some(a) = NOW.lock().unwrap_or_else(|e| e.into_inner()).as_ref() {
        a.store(STOP, Ordering::Relaxed);
    }
}

pub fn cancel() {
    if let Some(a) = NOW.lock().unwrap_or_else(|e| e.into_inner()).take() {
        a.store(CANCEL, Ordering::Relaxed);
    }
}
