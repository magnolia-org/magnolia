//! getting the sound of a video without playing it.

use magnolia_core::subtitles::sync::SAMPLE_RATE;

use super::ffi::*;
use super::handle::{check, run_command, set_option, Context};

/// how long it takes to notice that it should stop.
const WAIT_SECONDS: f64 = 0.1;

const OPTIONS: &[(&str, &str)] = &[
    ("vid", "no"),
    ("sid", "no"),
    ("ytdl", "no"),
    // writes as fast as it can decode
    ("ao", "pcm"),
    ("ao-pcm-waveheader", "no"),
    ("audio-format", "s16"),
    ("audio-channels", "mono"),
    // reading ahead would load what comes after the part
    ("cache", "no"),
    // a torrent ends where its download does, and asking again right away doesn't change that
    ("stream-lavf-o", "reconnect=0"),
];

/// a part of the sound of a video.
pub struct Part<'a> {
    pub url: &'a str,
    /// mpv's id of the audio track
    pub track: &'a str,
    /// in seconds
    pub start: f64,
    pub end: f64,
}

/// the samples of a part, with one channel. it can be shorter when the video isn't there yet or
/// `should_stop` says so. blocks.
pub fn listen(part: &Part, mut should_stop: impl FnMut() -> bool) -> Result<Vec<f32>, String> {
    let folder = tempfile::tempdir().map_err(|e| format!("no place for the sound: {e}"))?;
    let file = folder.path().join("sound.pcm");

    let context = Context(unsafe { mpv_create() });
    if context.0.is_null() {
        return Err("mpv couldn't be created".to_string());
    }
    for (name, value) in OPTIONS {
        set_option(context.0, name, value)?;
    }
    set_option(context.0, "ao-pcm-file", &file.to_string_lossy())?;
    set_option(context.0, "audio-samplerate", &SAMPLE_RATE.to_string())?;
    set_option(context.0, "aid", part.track)?;
    set_option(context.0, "start", &format!("{:.3}", part.start))?;
    set_option(context.0, "end", &format!("{:.3}", part.end))?;
    check(unsafe { mpv_initialize(context.0) })?;
    run_command(context.0, &["loadfile", part.url])?;

    while !should_stop() {
        // SAFETY: the event stays valid until the next call
        let event = unsafe { (*mpv_wait_event(context.0, WAIT_SECONDS)).event_id };
        if matches!(event, MPV_EVENT_END_FILE | MPV_EVENT_SHUTDOWN) {
            break;
        }
    }
    // only finishes the file once it is gone
    drop(context);
    // without any sound there is no file
    let bytes = std::fs::read(&file).unwrap_or_default();
    let samples = bytes.as_chunks::<2>().0.iter().map(|sample| f32::from(i16::from_le_bytes(*sample)) / 32_768.0);
    let expected = ((part.end - part.start) * SAMPLE_RATE as f64) as usize;
    Ok(samples.take(expected).collect())
}
