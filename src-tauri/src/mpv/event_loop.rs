//! tells the page what mpv is doing.

use magnolia_core::net;
use magnolia_core::watch_state::{is_ending_chapter, is_skippable_chapter, CompletionTracker};
use serde::Serialize;
use serde_json::Value;
use std::ffi::{c_int, c_void, CString};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;
use std::thread::JoinHandle;
use tauri::{AppHandle, Emitter};

use super::ffi::*;
use super::property::{read_property, read_text};
use super::wake_lock::WakeLock;

/// how long stopping the loop can take.
const WAIT_SECONDS: f64 = 0.1;

const END_OF_FILE: c_int = 0;
const END_BY_ERROR: c_int = 4;

const OBSERVED_PROPERTIES: &[(&str, c_int)] = &[
    ("time-pos", MPV_FORMAT_DOUBLE),
    ("duration", MPV_FORMAT_DOUBLE),
    ("pause", MPV_FORMAT_FLAG),
    ("seeking", MPV_FORMAT_FLAG),
    ("paused-for-cache", MPV_FORMAT_FLAG),
    ("eof-reached", MPV_FORMAT_FLAG),
    ("demuxer-cache-state", MPV_FORMAT_NODE),
    ("track-list", MPV_FORMAT_NODE),
    ("chapter-list", MPV_FORMAT_NODE),
    ("width", MPV_FORMAT_INT64),
    ("height", MPV_FORMAT_INT64),
    ("hwdec-current", MPV_FORMAT_NODE),
];

#[derive(Serialize, Clone)]
struct Progress {
    time_pos: f64,
    duration: f64,
    is_playing: bool,
    /// out of data in the middle of playing
    is_buffering: bool,
    /// waiting for data after a seek
    is_seeking: bool,
}

/// a part of the video that is in memory, in seconds.
#[derive(Serialize, Clone, PartialEq)]
struct TimeRange {
    start: f64,
    end: f64,
}

#[derive(Serialize, Clone)]
struct Track {
    id: i64,
    track_type: String,
    title: String,
    lang: String,
    selected: bool,
    codec: Option<String>,
    demux_channels: Option<String>,
    forced: Option<bool>,
    external: Option<bool>,
    external_filename: Option<String>,
}

#[derive(Serialize, Clone)]
struct Chapter {
    time: f64,
    title: String,
    is_ending: bool,
    is_skippable: bool,
}

/// an mpv client that only receives events.
struct EventClient(*mut c_void);

// SAFETY: mpv's functions can be called from any thread
unsafe impl Send for EventClient {}

impl Drop for EventClient {
    fn drop(&mut self) {
        unsafe { mpv_destroy(self.0) };
    }
}

/// runs until it is dropped.
pub struct EventLoop {
    stop: Arc<AtomicBool>,
    thread: Option<JoinHandle<()>>,
}

impl EventLoop {
    /// `client` belongs to the loop from here on.
    pub fn start(client: *mut c_void, app: AppHandle) -> std::io::Result<Self> {
        let client = EventClient(client);
        let stop = Arc::new(AtomicBool::new(false));
        let should_stop = stop.clone();
        let thread = std::thread::Builder::new().name("mpv-events".into()).spawn(move || {
            let emit = move |event: &str, payload| {
                if let Err(e) = app.emit(event, payload) {
                    log::error!("failed to emit {event}: {e}");
                }
            };
            run(client, Playback::new(emit), &should_stop);
        })?;
        Ok(Self { stop, thread: Some(thread) })
    }
}

impl Drop for EventLoop {
    fn drop(&mut self) {
        self.stop.store(true, Ordering::Relaxed);
        if let Some(thread) = self.thread.take() {
            let _ = thread.join();
        }
    }
}

fn run(client: EventClient, mut playback: Playback, stop: &AtomicBool) {
    for (name, format) in OBSERVED_PROPERTIES {
        let c_name = CString::new(*name).expect("property names have no null bytes");
        if unsafe { mpv_observe_property(client.0, 0, c_name.as_ptr(), *format) } < 0 {
            log::warn!("mpv doesn't know the property {name}");
        }
    }
    unsafe { mpv_request_log_messages(client.0, c"warn".as_ptr()) };

    while !stop.load(Ordering::Relaxed) {
        // SAFETY: the event and its data stay valid until the next call, and the id says what kind
        // of data it is
        unsafe {
            let event = &*mpv_wait_event(client.0, WAIT_SECONDS);
            match event.event_id {
                MPV_EVENT_NONE => {}
                MPV_EVENT_SHUTDOWN => break,
                MPV_EVENT_START_FILE => playback.start_file(),
                MPV_EVENT_FILE_LOADED => playback.open_file(),
                MPV_EVENT_PLAYBACK_RESTART => playback.restart(),
                MPV_EVENT_SEEK => playback.end_reported = false,
                MPV_EVENT_END_FILE => {
                    let reason = event.data.cast::<MpvEventEndFile>().as_ref().map_or(-1, |end| end.reason);
                    playback.end_file(reason);
                }
                MPV_EVENT_PROPERTY_CHANGE => {
                    if let Some(property) = event.data.cast::<MpvEventProperty>().as_ref() {
                        playback.change_property(&read_text(property.name), read_property(property));
                    }
                }
                MPV_EVENT_LOG_MESSAGE => {
                    if let Some(message) = event.data.cast::<MpvEventLogMessage>().as_ref() {
                        log_message(message.log_level, &read_text(message.prefix), &read_text(message.text));
                    }
                }
                _ => {}
            }
        }
        // asked for here, since mpv can send its events before the property changes that go with them
        if playback.has_picture && !is_buffering(&client) {
            playback.show_file();
        }
    }
}

fn is_buffering(client: &EventClient) -> bool {
    let mut flag: c_int = 0;
    let name = c"paused-for-cache".as_ptr();
    // SAFETY: a flag is written as an int
    let result = unsafe { mpv_get_property(client.0, name, MPV_FORMAT_FLAG, (&raw mut flag).cast()) };
    result >= 0 && flag != 0
}

fn log_message(level: c_int, source: &str, text: &str) {
    // mpv names the url it failed to open, which can hold an api key
    let text: Vec<String> = text.split_whitespace().map(hide_secrets).collect();
    let text = text.join(" ");
    // syncing subtitles reads a torrent up to where its download ends
    if text.ends_with("partial file") {
        return;
    }
    // smaller is worse
    if level <= MPV_LOG_LEVEL_ERROR {
        log::error!("[mpv/{source}] {text}");
    } else {
        log::warn!("[mpv/{source}] {text}");
    }
}

fn hide_secrets(word: &str) -> String {
    match word.find("http") {
        Some(start) if word.contains("://") => format!("{}{}", &word[..start], net::without_secrets(&word[start..])),
        _ => word.to_string(),
    }
}

/// gets the name of an event and what it carries.
type SendEvent = Box<dyn Fn(&str, Value)>;

/// what mpv said last.
struct Playback {
    send: SendEvent,
    wake_lock: WakeLock,
    completion: CompletionTracker,
    time: f64,
    duration: f64,
    /// mpv only says when this changes and keeps it from one file to the next, so nothing else may
    /// set it
    paused: bool,
    has_file: bool,
    buffering: bool,
    seeking: bool,
    /// width and height
    size: (i64, i64),
    cached: Vec<TimeRange>,
    /// opened, but its first picture isn't there yet
    is_new_file: bool,
    /// has its first picture, but the page isn't told until enough is loaded to keep playing
    has_picture: bool,
    /// mpv holds the last picture at the end, and only says that the file ended once it is closed
    end_reported: bool,
}

impl Playback {
    fn new(send: impl Fn(&str, Value) + 'static) -> Self {
        Self {
            send: Box::new(send),
            wake_lock: WakeLock::default(),
            completion: CompletionTracker::default(),
            time: 0.0,
            duration: 0.0,
            paused: false,
            has_file: false,
            buffering: false,
            seeking: false,
            size: (0, 0),
            cached: Vec::new(),
            is_new_file: false,
            has_picture: false,
            end_reported: false,
        }
    }

    fn start_file(&mut self) {
        self.completion.reset();
        self.end_reported = false;
        self.buffering = false;
        self.size = (0, 0);
        self.has_picture = false;
    }

    fn open_file(&mut self) {
        self.has_file = true;
        self.is_new_file = true;
    }

    fn restart(&mut self) {
        if std::mem::take(&mut self.is_new_file) {
            self.has_picture = true;
        }
        self.wake_lock.set(self.is_playing());
    }

    fn show_file(&mut self) {
        self.has_picture = false;
        self.emit("file_loaded", ());
        self.emit_progress();
    }

    fn is_playing(&self) -> bool {
        self.has_file && !self.paused
    }

    fn change_property(&mut self, name: &str, value: Value) {
        match name {
            "time-pos" => {
                let Some(time) = value.as_f64() else { return };
                self.time = time;
                if self.completion.on_position(time, self.duration) {
                    self.emit("mpv-playback-completed", ());
                }
                self.emit_progress();
            }
            "duration" => {
                let Some(duration) = value.as_f64() else { return };
                self.duration = duration;
                self.emit_progress();
            }
            "pause" => {
                self.paused = value == true;
                self.wake_lock.set(self.is_playing());
                self.emit_progress();
            }
            "seeking" => {
                self.seeking = value == true;
                self.emit_progress();
            }
            "paused-for-cache" => {
                self.buffering = value == true;
                self.emit_progress();
            }
            "eof-reached" => {
                let ended = value == true;
                if ended && !self.end_reported {
                    self.report_end(END_OF_FILE);
                }
                self.end_reported = ended;
            }
            "demuxer-cache-state" => self.change_cached(read_cached_ranges(&value)),
            "track-list" => {
                let tracks: Vec<Track> = value.as_array().into_iter().flatten().map(read_track).collect();
                if !tracks.is_empty() {
                    self.emit("mpv-tracks-update", tracks);
                }
            }
            "chapter-list" => {
                let chapters: Vec<Chapter> = value.as_array().into_iter().flatten().map(read_chapter).collect();
                let starts = chapters.iter().map(|chapter| (chapter.time, chapter.title.clone())).collect();
                self.completion.set_chapters(starts);
                self.emit("mpv-chapters-update", chapters);
            }
            "width" => self.change_size((value.as_i64().unwrap_or(0), self.size.1)),
            "height" => self.change_size((self.size.0, value.as_i64().unwrap_or(0))),
            "hwdec-current" => match value.as_str() {
                Some("no") => log::info!("decoding on the cpu"),
                Some(decoder) => log::info!("decoding with {decoder}"),
                None => {}
            },
            _ => {}
        }
    }

    fn change_size(&mut self, size: (i64, i64)) {
        let is_known = size.0 > 0 && size.1 > 0;
        if is_known && size != self.size {
            self.emit("resize_window", size);
        }
        self.size = size;
    }

    fn change_cached(&mut self, cached: Vec<TimeRange>) {
        // this grows many times a second, so only what can be seen is passed on
        let is_close = |a: f64, b: f64| (a - b).abs() < 0.5;
        let is_same = self.cached.len() == cached.len()
            && self.cached.iter().zip(&cached).all(|(a, b)| is_close(a.start, b.start) && is_close(a.end, b.end));
        if !is_same {
            self.cached = cached;
            self.emit("mpv-seekable-ranges", self.cached.clone());
        }
    }

    fn end_file(&mut self, reason: c_int) {
        self.has_file = false;
        self.has_picture = false;
        if reason != END_OF_FILE || !self.end_reported {
            self.report_end(reason);
        }
        self.end_reported = reason == END_OF_FILE;
    }

    fn report_end(&mut self, reason: c_int) {
        // otherwise the player was closed or got another file, which says nothing about whether this
        // one was watched
        let ended_by_itself = reason == END_OF_FILE || reason == END_BY_ERROR;
        if ended_by_itself && self.completion.on_end(self.time, self.duration) {
            self.emit("mpv-playback-completed", ());
        }
        let reason_name = match reason {
            END_OF_FILE => "eof",
            2 => "stop",
            3 => "quit",
            END_BY_ERROR => "error",
            5 => "redirect",
            _ => "unknown",
        };
        self.emit("mpv-end-file", reason_name);

        self.time = if reason == END_OF_FILE { self.duration.max(self.time) } else { 0.0 };
        self.buffering = false;
        self.seeking = false;
        self.wake_lock.set(false);
        self.emit_progress();
    }

    fn emit_progress(&self) {
        self.emit(
            "mpv-progress-update",
            Progress {
                time_pos: self.time,
                duration: self.duration,
                is_playing: self.is_playing(),
                is_buffering: self.buffering,
                is_seeking: self.seeking,
            },
        );
    }

    fn emit(&self, event: &str, payload: impl Serialize) {
        match serde_json::to_value(payload) {
            Ok(payload) => (self.send)(event, payload),
            Err(e) => log::error!("failed to emit {event}: {e}"),
        }
    }
}

fn read_cached_ranges(state: &Value) -> Vec<TimeRange> {
    let ranges = state["seekable-ranges"].as_array().into_iter().flatten();
    ranges
        .filter_map(|range| Some(TimeRange { start: range["start"].as_f64()?.max(0.0), end: range["end"].as_f64()? }))
        .filter(|range| range.start <= range.end)
        .collect()
}

fn read_track(track: &Value) -> Track {
    let text = |key: &str| track[key].as_str().map(String::from);
    Track {
        id: track["id"].as_i64().unwrap_or(0),
        track_type: text("type").unwrap_or_default(),
        title: text("title").unwrap_or_default(),
        lang: text("lang").unwrap_or_default(),
        selected: track["selected"] == true,
        codec: text("codec"),
        demux_channels: text("demux-channels"),
        forced: track["forced"].as_bool(),
        external: track["external"].as_bool(),
        external_filename: text("external-filename"),
    }
}

fn read_chapter(chapter: &Value) -> Chapter {
    let title = chapter["title"].as_str().unwrap_or_default();
    Chapter {
        time: chapter["time"].as_f64().unwrap_or(0.0),
        title: title.to_string(),
        is_ending: is_ending_chapter(title),
        is_skippable: is_skippable_chapter(title),
    }
}

#[cfg(test)]
mod tests {
    use super::super::handle::{set_option, OPTIONS};
    use super::*;
    use serde_json::json;
    use std::io::{Read, Write};
    use std::sync::mpsc::{channel, Receiver};
    use std::time::{Duration, Instant};

    /// ten seconds of silence.
    fn silent_wav() -> Vec<u8> {
        const RATE: u32 = 8000;
        let samples = vec![128; RATE as usize * 10];
        let mut wav = b"RIFF".to_vec();
        wav.extend((36 + samples.len() as u32).to_le_bytes());
        wav.extend(b"WAVEfmt ");
        wav.extend(16u32.to_le_bytes());
        // pcm with one channel, 8 bits a sample
        wav.extend([1u16, 1].map(u16::to_le_bytes).concat());
        wav.extend([RATE, RATE].map(u32::to_le_bytes).concat());
        wav.extend([1u16, 8].map(u16::to_le_bytes).concat());
        wav.extend(b"data");
        wav.extend((samples.len() as u32).to_le_bytes());
        wav.extend(samples);
        wav
    }

    fn command(mpv: *mut c_void, args: &[&str]) {
        let args: Vec<CString> = args.iter().map(|arg| CString::new(*arg).unwrap()).collect();
        let mut pointers: Vec<_> = args.iter().map(|arg| arg.as_ptr()).collect();
        pointers.push(std::ptr::null());
        assert!(unsafe { mpv_command(mpv, pointers.as_mut_ptr()) } >= 0, "{args:?} failed");
    }

    /// the last `is_playing` the page heard within half a second.
    fn is_playing(events: &Receiver<(String, Value)>) -> Option<bool> {
        let end = Instant::now() + Duration::from_millis(500);
        let mut playing = None;
        while let Ok((name, payload)) = events.recv_timeout(end.saturating_duration_since(Instant::now())) {
            if name == "mpv-progress-update" {
                playing = payload["is_playing"].as_bool();
            }
        }
        playing
    }

    #[test]
    fn the_page_knows_whether_every_video_plays() {
        let folder = tempfile::tempdir().unwrap();
        let file = folder.path().join("silence.wav");
        std::fs::write(&file, silent_wav()).unwrap();
        let file = file.to_str().unwrap();

        let mpv = unsafe { mpv_create() };
        for (name, value) in [("vo", "null"), ("ao", "null"), ("keep-open", "yes"), ("idle", "yes")] {
            set_option(mpv, name, value).unwrap();
        }
        assert!(unsafe { mpv_initialize(mpv) } >= 0);
        let client = EventClient(unsafe { mpv_create_client(mpv, c"events".as_ptr()) });
        let (send, events) = channel();
        let stop = Arc::new(AtomicBool::new(false));
        let should_stop = stop.clone();
        let thread = std::thread::spawn(move || {
            let playback = Playback::new(move |event, payload| drop(send.send((event.to_string(), payload))));
            run(client, playback, &should_stop);
        });

        for _ in 0..2 {
            command(mpv, &["loadfile", file, "replace"]);
            assert_eq!(is_playing(&events), Some(true), "after opening");
            set_option(mpv, "pause", "yes").unwrap();
            assert_eq!(is_playing(&events), Some(false), "after pausing");
            set_option(mpv, "pause", "no").unwrap();
            assert_eq!(is_playing(&events), Some(true), "after resuming");
            command(mpv, &["stop"]);
            assert_eq!(is_playing(&events), Some(false), "after stopping");
        }
        // straight from one video to the next, as with episodes
        command(mpv, &["loadfile", file, "replace"]);
        command(mpv, &["loadfile", file, "replace"]);
        assert_eq!(is_playing(&events), Some(true), "after switching");
        command(mpv, &["seek", "100", "absolute-percent"]);
        assert_eq!(is_playing(&events), Some(false), "at the end");

        stop.store(true, Ordering::Relaxed);
        thread.join().unwrap();
        unsafe { mpv_destroy(mpv) };
    }

    #[test]
    fn the_page_waits_until_enough_is_loaded() {
        let wav = silent_wav();
        // two of the ten seconds, then nothing until the test says so
        let (first, rest) = wav.split_at(2 * 8000);
        let (first, rest, size) = (first.to_vec(), rest.to_vec(), wav.len());
        let server = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
        let url = format!("http://{}/silence.wav", server.local_addr().unwrap());
        let (send_rest, may_send_rest) = channel::<()>();
        let server = std::thread::spawn(move || {
            let (mut player, _) = server.accept().unwrap();
            let _ = player.read(&mut [0; 4096]);
            write!(player, "HTTP/1.1 200 OK\r\nContent-Length: {size}\r\n\r\n").unwrap();
            player.write_all(&first).unwrap();
            may_send_rest.recv().unwrap();
            player.write_all(&rest).unwrap();
        });

        let mpv = unsafe { mpv_create() };
        let options = ["cache", "cache-pause-initial", "cache-pause-wait"];
        for (name, value) in OPTIONS.iter().filter(|(name, _)| options.contains(name)) {
            set_option(mpv, name, value).unwrap();
        }
        for (name, value) in [("vo", "null"), ("ao", "null"), ("idle", "yes")] {
            set_option(mpv, name, value).unwrap();
        }
        assert!(unsafe { mpv_initialize(mpv) } >= 0);
        let client = EventClient(unsafe { mpv_create_client(mpv, c"events".as_ptr()) });
        let (send, events) = channel();
        let stop = Arc::new(AtomicBool::new(false));
        let should_stop = stop.clone();
        let thread = std::thread::spawn(move || {
            let playback = Playback::new(move |event, _| drop(send.send(event.to_string())));
            run(client, playback, &should_stop);
        });
        let is_shown = |seconds| {
            let end = Instant::now() + Duration::from_secs(seconds);
            std::iter::from_fn(|| events.recv_timeout(end.saturating_duration_since(Instant::now())).ok())
                .any(|event| event == "file_loaded")
        };

        command(mpv, &["loadfile", &url, "replace"]);
        assert!(!is_shown(2), "shown with too little to play");
        send_rest.send(()).unwrap();
        assert!(is_shown(5), "never shown");

        stop.store(true, Ordering::Relaxed);
        thread.join().unwrap();
        unsafe { mpv_destroy(mpv) };
        server.join().unwrap();
    }

    #[test]
    fn cached_ranges_are_read() {
        let state = json!({ "seekable-ranges": [{ "start": -1.0, "end": 20.0 }, { "start": 30.0 }, { "start": 9.0, "end": 5.0 }] });
        assert!(read_cached_ranges(&state) == [TimeRange { start: 0.0, end: 20.0 }]);
        assert!(read_cached_ranges(&Value::Null).is_empty());
    }

    #[test]
    fn logged_urls_lose_their_secrets() {
        assert_eq!(hide_secrets("'https://example.com/a?token=secret'"), "'https://example.com/a");
        assert_eq!(hide_secrets("http:"), "http:");
        assert_eq!(hide_secrets("decoder"), "decoder");
    }
}
