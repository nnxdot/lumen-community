//! A Mac's own speech recognition on the device (round 9, lane voice; feature `mac-speech`, off by default): the
//! Speech framework's recogniser for her language with `requiresOnDeviceRecognition`, fed from the microphone by an
//! AVAudioEngine tap (today's Lumen did the same in Lumen Helper's `listen`). Where this Mac can recognise her
//! language only on Apple's servers, it is `online` and nothing is heard: Lumen never sends what she says anywhere.
//! The system asks for speech recognition and for the microphone the first time (Info.plist says why).
//!
//! WRITTEN AND NEVER COMPILED: the lane had no macOS target. Build it once on a Mac with `--features mac-speech`, hear
//! it, then turn the feature on in Cargo.toml's default.

use std::{
    cell::RefCell,
    ptr::NonNull,
    sync::atomic::{AtomicU64, Ordering},
};

use block2::RcBlock;
use objc2::{rc::Retained, AllocAnyThread};
use objc2_avf_audio::{AVAudioEngine, AVAudioPCMBuffer, AVAudioTime};
use objc2_foundation::{NSArray, NSError, NSLocale, NSString};
use objc2_speech::{
    SFSpeechAudioBufferRecognitionRequest, SFSpeechRecognitionResult, SFSpeechRecognitionTask, SFSpeechRecognizer,
    SFSpeechRecognizerAuthorizationStatus,
};

use super::{Heard, Main, Tell};

struct Now {
    engine: Retained<AVAudioEngine>,
    request: Retained<SFSpeechAudioBufferRecognitionRequest>,
    task: Retained<SFSpeechRecognitionTask>,
    _recogniser: Retained<SFSpeechRecognizer>,
    stopping: bool,
}

thread_local! {
    // On the main thread only: the commands are synchronous Tauri commands, which run there.
    static NOW: RefCell<Option<Now>> = const { RefCell::new(None) };
}
/// Which hearing a late answer belongs to.
static SEQ: AtomicU64 = AtomicU64::new(0);

fn recogniser(lang: &str) -> Option<Retained<SFSpeechRecognizer>> {
    unsafe {
        let locale = NSLocale::localeWithLocaleIdentifier(&NSString::from_str(lang));
        SFSpeechRecognizer::initWithLocale(SFSpeechRecognizer::alloc(), &locale)
    }
}

pub fn caps(lang: &str) -> &'static str {
    unsafe {
        let s = SFSpeechRecognizer::authorizationStatus();
        if s == SFSpeechRecognizerAuthorizationStatus::Denied || s == SFSpeechRecognizerAuthorizationStatus::Restricted {
            return "denied";
        }
        match recogniser(lang) {
            None => "none",
            Some(r) if !r.supportsOnDeviceRecognition() => "online",
            Some(_) => "yes",
        }
    }
}

pub fn listen(lang: &str, hints: Vec<String>, tell: Tell, main: Main) -> Result<(), &'static str> {
    let seq = SEQ.fetch_add(1, Ordering::Relaxed) + 1;
    let status = unsafe { SFSpeechRecognizer::authorizationStatus() };
    if status == SFSpeechRecognizerAuthorizationStatus::Authorized {
        return start(lang, &hints, tell, seq);
    }
    if status != SFSpeechRecognizerAuthorizationStatus::NotDetermined {
        return Err("denied");
    }
    // The system's own prompt, once; its answer comes on a queue of its own, and the hearing starts on the main thread.
    let lang = lang.to_string();
    let block = RcBlock::new(move |s: SFSpeechRecognizerAuthorizationStatus| {
        let (lang, hints, tell) = (lang.clone(), hints.clone(), tell.clone());
        let ok = s == SFSpeechRecognizerAuthorizationStatus::Authorized;
        main(Box::new(move || {
            if SEQ.load(Ordering::Relaxed) != seq {
                return;
            }
            if !ok {
                return tell(Heard::End { why: Some("denied") });
            }
            if let Err(why) = start(&lang, &hints, tell.clone(), seq) {
                tell(Heard::End { why: Some(why) });
            }
        }));
    });
    unsafe { SFSpeechRecognizer::requestAuthorization(&block) };
    Ok(())
}

/// On the main thread, with recognition allowed.
fn start(lang: &str, hints: &[String], tell: Tell, seq: u64) -> Result<(), &'static str> {
    unsafe {
        let r = recogniser(lang).ok_or("none")?;
        if !r.supportsOnDeviceRecognition() {
            return Err("online");
        }
        if !r.isAvailable() {
            return Err("none");
        }
        let request = SFSpeechAudioBufferRecognitionRequest::new();
        request.setShouldReportPartialResults(true);
        // On the device, or not at all.
        request.setRequiresOnDeviceRecognition(true);
        // r23-dictionary: the words her dictionary says to expect (at most 100, as Apple asks).
        if !hints.is_empty() {
            let words: Vec<Retained<NSString>> = hints.iter().map(|h| NSString::from_str(h)).collect();
            request.setContextualStrings(&NSArray::from_retained_slice(&words));
        }
        let engine = AVAudioEngine::new();
        let input = engine.inputNode();
        let format = input.outputFormatForBus(0);
        let feed = request.clone();
        let t2 = tell.clone();
        let last = std::cell::Cell::new(0.0f64);
        let tap = RcBlock::new(move |buf: NonNull<AVAudioPCMBuffer>, when: NonNull<AVAudioTime>| {
            let b = buf.as_ref();
            feed.appendAudioPCMBuffer(b);
            // The level, a dozen times a second.
            let at = when.as_ref().sampleTime() as f64 / 48_000.0;
            if (at - last.get()).abs() < 0.08 {
                return;
            }
            last.set(at);
            let ch = b.floatChannelData();
            let n = b.frameLength() as usize;
            if ch.is_null() || n == 0 {
                return;
            }
            let samples = std::slice::from_raw_parts((*ch).as_ptr(), n);
            let rms = (samples.iter().map(|x| x * x).sum::<f32>() / n as f32).sqrt();
            let db = 20.0 * rms.max(1e-6).log10();
            t2(Heard::Level { n: ((db + 60.0) / 60.0).clamp(0.0, 1.0) });
        });
        input.installTapOnBus_bufferSize_format_block(0, 1024, Some(&format), RcBlock::as_ptr(&tap));
        engine.prepare();
        if engine.startAndReturnError().is_err() {
            input.removeTapOnBus(0);
            return Err("no-mic");
        }
        let t3 = tell.clone();
        let answer = RcBlock::new(move |result: *mut SFSpeechRecognitionResult, error: *mut NSError| {
            if SEQ.load(Ordering::Relaxed) != seq {
                return;
            }
            if let Some(res) = result.as_ref() {
                let text = res.bestTranscription().formattedString().to_string();
                if res.isFinal() {
                    if !text.trim().is_empty() {
                        t3(Heard::Final { text });
                    }
                    finish(seq, &t3, None);
                    return;
                }
                t3(Heard::Part { text });
            }
            if !error.is_null() {
                let stopping = NOW.with(|n| n.borrow().as_ref().is_some_and(|x| x.stopping));
                finish(seq, &t3, if stopping { None } else { Some("failed") });
            }
        });
        let task = r.recognitionTaskWithRequest_resultHandler(&request, &answer);
        NOW.with(|n| *n.borrow_mut() = Some(Now { engine, request, task, _recogniser: r, stopping: false }));
        Ok(())
    }
}

/// The hearing is over: the microphone is let go and the page told once.
fn finish(seq: u64, tell: &Tell, why: Option<&'static str>) {
    if SEQ.load(Ordering::Relaxed) != seq {
        return;
    }
    let was = NOW.with(|n| n.borrow_mut().take());
    if let Some(x) = was {
        unsafe {
            x.engine.stop();
            x.engine.inputNode().removeTapOnBus(0);
        }
        tell(Heard::End { why });
    }
}

pub fn stop() {
    NOW.with(|n| {
        if let Some(x) = n.borrow_mut().as_mut() {
            x.stopping = true;
            unsafe {
                x.engine.stop();
                x.engine.inputNode().removeTapOnBus(0);
                x.request.endAudio();
            }
        }
    });
}

pub fn cancel() {
    SEQ.fetch_add(1, Ordering::Relaxed);
    if let Some(x) = NOW.with(|n| n.borrow_mut().take()) {
        unsafe {
            x.task.cancel();
            x.engine.stop();
            x.engine.inputNode().removeTapOnBus(0);
        }
    }
}
