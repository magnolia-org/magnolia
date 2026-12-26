//! keeps subtitles from outside the video in time with it. it listens along in the background,
//! ahead of what is played, and moves the subtitles once it is sure where they belong.

use magnolia_core::subtitles::sync::{self, Line, Speech, Timing, SAMPLE_RATE};
use magnolia_core::Core;
use serde::Serialize;
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};
use tauri::{AppHandle, Emitter, Manager};

use crate::mpv::{listen, MpvHandle, Part, SharedMpv};

/// seconds that are listened to at once.
const PART: f64 = 120.0;
/// sound can begin a little later than the video, which would shift what is heard first.
const FIRST_SECOND: f64 = 32.0;
/// only credits.
const LAST_SECONDS: f64 = 60.0;
/// less than this isn't worth opening the video for.
const MIN_PART: f64 = 5.0;
/// fewer lines could fit anywhere.
const MIN_LINES: usize = 20;
/// moving subtitles by less than this can't be noticed.
const MIN_CHANGE: f64 = 0.15;
/// how often to look for more of a video that is still loading.
const RETRY: Duration = Duration::from_secs(3);
/// how long nothing new was heard before the download is called too slow.
const STALLED: Duration = Duration::from_secs(15);
/// how far off, as a share of the video, a time guessed from a position in the file can be.
const GUESS_ERROR: f64 = 0.02;

/// a link is loaded a second time for its sound. after this many seconds, only samples are.
const LINK_START: f64 = 480.0;
const SAMPLE: f64 = 60.0;
const SAMPLE_INTERVAL: f64 = 180.0;
/// how far ahead of the player samples are taken.
const SAMPLES_AHEAD: f64 = 600.0;
/// a player with less than this many seconds left needs the connection for itself.
const MIN_BUFFER: f64 = 20.0;

/// how far the sync of the shown subtitles is, for the page.
#[derive(Debug, Clone, Copy, PartialEq, Serialize)]
#[serde(tag = "state", rename_all = "snake_case")]
enum SyncStatus {
    /// `is_waiting` when the download doesn't get any further
    Listening { is_waiting: bool },
    /// they fit as they are
    InTime,
    /// by about this many seconds, later when positive
    Moved { seconds: f64 },
    /// everything was heard, and they fit nowhere
    Failed,
}

#[derive(Default)]
pub struct SubtitleSync {
    /// stops the one that runs
    stop: Mutex<Arc<AtomicBool>>,
    /// kept for the next subtitles of the same video
    heard: Mutex<Option<(Source, Arc<Mutex<Speech>>)>>,
}

/// where the sound comes from.
#[derive(Clone, PartialEq)]
struct Source {
    url: String,
    track: String,
}

impl SubtitleSync {
    pub fn stop(&self) {
        self.stop.lock().unwrap().store(true, Ordering::Relaxed);
    }

    /// starts over with the subtitles that are shown now.
    pub fn start(&self, app: AppHandle) {
        let stop = Arc::new(AtomicBool::new(false));
        let before = std::mem::replace(&mut *self.stop.lock().unwrap(), stop.clone());
        before.store(true, Ordering::Relaxed);
        let run = move || {
            let core = app.state::<Arc<Core>>();
            let player = Player { mpv: app.state::<SharedMpv>().inner().clone() };
            let Some(job) = Job::new(&core, player, stop) else { return };
            let speech = app.state::<SubtitleSync>().speech_of(&job.source);
            job.run(&speech, |status| {
                if let Err(e) = app.emit("subtitle-sync-status", status) {
                    log::warn!("failed to emit subtitle-sync-status: {e}");
                }
            });
        };
        if let Err(e) = std::thread::Builder::new().name("subtitle-sync".into()).spawn(run) {
            log::warn!("failed to start syncing subtitles: {e}");
        }
    }

    fn speech_of(&self, source: &Source) -> Arc<Mutex<Speech>> {
        let mut heard = self.heard.lock().unwrap();
        match &*heard {
            Some((known, speech)) if known == source => speech.clone(),
            _ => heard.insert((source.clone(), Arc::default())).1.clone(),
        }
    }
}

/// what the player is doing.
struct Player {
    mpv: SharedMpv,
}

impl Player {
    fn ask<T>(&self, question: impl FnOnce(&MpvHandle) -> Option<T>) -> Option<T> {
        question(&*self.mpv.lock().ok()?)
    }

    fn number(&self, property: &str) -> Option<f64> {
        self.ask(|mpv| mpv.property(property))?.parse().ok()
    }

    fn is_short_of_data(&self) -> bool {
        self.ask(|mpv| {
            let is = |property: &str| mpv.property(property).as_deref() == Some("yes");
            let buffer: Option<f64> = mpv.property("demuxer-cache-duration")?.parse().ok();
            Some(is("paused-for-cache") || (buffer? < MIN_BUFFER && !is("demuxer-cache-idle")))
        })
        .unwrap_or(false)
    }
}

/// syncing one subtitle file.
struct Job {
    player: Player,
    stop: Arc<AtomicBool>,
    source: Source,
    /// links are read from the internet a second time, everything else from the disk
    is_link: bool,
    duration: f64,
    path: PathBuf,
    extension: String,
    /// as it was before it moved
    content: Vec<u8>,
    lines: Vec<Line>,
    /// what can be read of the video by now, as shares of the file
    downloaded: Box<dyn Fn() -> Vec<(f64, f64)>>,
}

impl Job {
    /// none when the subtitles that are shown can't be moved.
    fn new(core: &Arc<Core>, player: Player, stop: Arc<AtomicBool>) -> Option<Self> {
        let path = player.ask(shown_file)?;
        if !core.subtitle_downloads.owns(&path) {
            return None;
        }
        let url = player.ask(|mpv| mpv.property("path"))?;
        let track = player.ask(|mpv| mpv.property("aid")).filter(|track| track != "no")?;
        let extension = path.extension()?.to_str()?.to_lowercase();
        let content = std::fs::read(&path).ok()?;
        let lines = sync::spoken_lines(&content, &extension);
        if lines.len() < MIN_LINES {
            return None;
        }
        let (backend, video) = (core.clone(), url.clone());
        Some(Self {
            downloaded: Box::new(move || backend.torrents.downloaded_shares(&video)),
            duration: player.number("duration").filter(|duration| *duration > 0.0)?,
            is_link: !core.torrents.serves(&url),
            source: Source { url: core.torrents.downloaded_url(&url), track },
            player,
            stop,
            path,
            extension,
            content,
            lines,
        })
    }

    fn run(&self, speech: &Mutex<Speech>, mut on_status: impl FnMut(SyncStatus)) {
        let started = Instant::now();
        let mut current = Timing::unchanged();
        let mut checked = 0.0;
        let mut last_heard = (0.0, started);
        let mut status = SyncStatus::Listening { is_waiting: false };
        on_status(status);
        while !self.is_stopped() {
            let has_more = self.listen_on(speech);
            let heard = speech.lock().unwrap().clone();
            // some sound can't be read however much is downloaded
            let is_done = self.gap_after(&heard, 0.0).is_none() || (!has_more && self.is_downloaded());
            if heard.heard() > last_heard.0 {
                last_heard = (heard.heard(), Instant::now());
            }
            let before = status;
            if let SyncStatus::Listening { is_waiting } = &mut status {
                *is_waiting = !has_more && !is_done && !self.is_link && last_heard.1.elapsed() > STALLED;
            }
            // comparing takes a while, so it waits until there is a lot more. parts can be a bit short
            let is_worth_it = heard.heard() >= checked * 1.25 + PART / 2.0;
            if is_done || heard.heard() > checked && (is_worth_it || !has_more) {
                checked = heard.heard();
                let is_new = matches!(status, SyncStatus::Listening { .. });
                let found = Timing::find(&self.lines, &heard)
                    .or_else(|| is_new.then(|| Timing::find_nearby(&self.lines, &heard)).flatten());
                let distance = found.as_ref().map(|timing| timing.distance(&current, &self.lines));
                match found.zip(distance) {
                    None => log::info!("no sure place for the subtitles after {checked:.0}s of sound"),
                    Some((_, distance)) if distance < MIN_CHANGE => {
                        log::info!("the subtitles are in time after {checked:.0}s of sound");
                        if matches!(status, SyncStatus::Listening { .. }) {
                            status = SyncStatus::InTime;
                        }
                    }
                    Some((timing, distance)) => {
                        if self.is_stopped() || !self.show(&timing) {
                            break;
                        }
                        let time = started.elapsed();
                        log::info!("moved the subtitles by {distance:.1}s after {time:.1?} with {checked:.0}s of sound");
                        status = SyncStatus::Moved { seconds: timing.typical_shift(&self.lines) };
                        current = timing;
                    }
                }
                if is_done && matches!(status, SyncStatus::Listening { .. }) {
                    status = SyncStatus::Failed;
                }
            }
            if status != before && !self.is_stopped() {
                on_status(status);
            }
            if is_done {
                break;
            }
            if !has_more {
                self.wait(RETRY);
            }
        }
    }

    /// listens to the next part that can be read. false when there is none right now.
    fn listen_on(&self, speech: &Mutex<Speech>) -> bool {
        if self.is_link && self.player.is_short_of_data() {
            return false;
        }
        let position = self.player.number("time-pos").unwrap_or(0.0);
        let parts = self.next_parts(&speech.lock().unwrap(), position);
        parts.into_iter().take_while(|_| !self.is_stopped()).any(|(start, end)| {
            let part = Part { url: &self.source.url, track: &self.source.track, start, end };
            let mut asked = Instant::now();
            let should_stop = || {
                let asks = self.is_link && asked.elapsed() >= Duration::from_secs(1);
                if asks {
                    asked = Instant::now();
                }
                self.is_stopped() || (asks && self.player.is_short_of_data())
            };
            let samples = listen(&part, should_stop).unwrap_or_else(|e| {
                log::warn!("failed to listen to the video: {e}");
                Vec::new()
            });
            if samples.len() < (MIN_PART * SAMPLE_RATE as f64) as usize {
                return false;
            }
            let result = speech.lock().unwrap().listen(start, &samples);
            result.inspect_err(|e| log::warn!("failed to find speech: {e}")).is_ok()
        })
    }

    /// what to listen to next, the most useful first. what comes after the player's position may not
    /// be downloaded yet while something before it is.
    fn next_parts(&self, speech: &Speech, position: f64) -> Vec<(f64, f64)> {
        if self.is_link && speech.heard() >= LINK_START {
            return self.next_sample(speech, position).into_iter().collect();
        }
        // a link that fails is slow, not incomplete
        let downloaded = if self.is_link { Vec::new() } else { (self.downloaded)() };
        let gaps = gaps(position, self.duration, &downloaded, |start| self.gap_after(speech, start));
        gaps.into_iter().map(|start| (start, (start + PART).min(self.duration))).collect()
    }

    fn next_sample(&self, speech: &Speech, position: f64) -> Option<(f64, f64)> {
        let first = (position / SAMPLE_INTERVAL).floor() * SAMPLE_INTERVAL;
        let starts = (0..).map(|index| first + f64::from(index) * SAMPLE_INTERVAL);
        let mut starts = starts.take_while(|start| *start < (position + SAMPLES_AHEAD).min(self.duration - SAMPLE));
        // parts end a little early, so the middle says whether one was heard
        let is_new = |start: &f64| *start >= FIRST_SECOND && speech.first_gap(start + SAMPLE / 2.0, start + SAMPLE * 0.6).is_some();
        starts.find(is_new).map(|start| (start, start + SAMPLE))
    }

    fn is_downloaded(&self) -> bool {
        !self.is_link && matches!((self.downloaded)()[..], [(start, end)] if start <= 0.0 && end >= 1.0)
    }

    fn gap_after(&self, speech: &Speech, start: f64) -> Option<f64> {
        speech.first_gap(start.max(FIRST_SECOND), self.duration - LAST_SECONDS)
    }

    /// has the player load the subtitles again after moving them. false when it shows others by now.
    fn show(&self, timing: &Timing) -> bool {
        let Some(moved) = sync::apply(&self.content, &self.extension, timing) else { return false };
        let shown = self.player.ask(|mpv| {
            if shown_file(mpv)? != self.path {
                return None;
            }
            std::fs::write(&self.path, moved).inspect_err(|e| log::warn!("failed to save the subtitles: {e}")).ok()?;
            let id = mpv.property("current-tracks/sub/id")?;
            mpv.command(&["sub-reload", &id]).inspect_err(|e| log::warn!("failed to reload the subtitles: {e}")).ok()
        });
        shown.is_some()
    }

    fn is_stopped(&self) -> bool {
        self.stop.load(Ordering::Relaxed)
    }

    fn wait(&self, time: Duration) {
        let end = Instant::now() + time;
        while !self.is_stopped() && Instant::now() < end {
            std::thread::sleep(Duration::from_millis(100));
        }
    }
}

/// where to go on listening. a piece that is missing right there shouldn't keep it from what is
/// downloaded further on, so that comes next.
fn gaps(position: f64, duration: f64, downloaded: &[(f64, f64)], gap_after: impl Fn(f64) -> Option<f64>) -> Vec<f64> {
    let is_downloaded = |time: &f64| {
        let share = time / duration;
        downloaded.iter().any(|(start, end)| (start - GUESS_ERROR..end + GUESS_ERROR).contains(&share))
    };
    let steps = (duration / PART) as u32;
    let later = (1..=steps).map(|step| position + f64::from(step) * PART).filter(|time| *time < duration);
    let earlier = (1..=steps).map(|step| f64::from(step) * PART).filter(|time| *time < position);
    let further = later.chain(earlier).filter_map(&gap_after).filter(is_downloaded);

    let mut gaps: Vec<f64> = Vec::new();
    for gap in [position, 0.0].into_iter().filter_map(&gap_after).chain(further) {
        if !gaps.contains(&gap) {
            gaps.push(gap);
        }
    }
    gaps
}

/// the file of the subtitles that are shown, none for those inside the video.
fn shown_file(mpv: &MpvHandle) -> Option<PathBuf> {
    mpv.property("current-tracks/sub/external-filename").map(PathBuf::from)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_missing_piece_is_skipped() {
        // everything up to 300 was heard, and what follows isn't there
        let gap_after = |start: f64| Some(start.max(300.0));
        let found = gaps(200.0, 1000.0, &[(0.0, 0.3), (0.5, 0.7)], gap_after);
        assert_eq!(found, [300.0, 560.0, 680.0]);
        assert!(gaps(200.0, 1000.0, &[(0.0, 1.0)], |_| None).is_empty());
    }

    /// plays the video at the address in `SYNC_VIDEO` with the subtitles in `SYNC_SUBTITLES`, which
    /// have to fit it, and checks that they get back in time after being moved. `SYNC_ALONG` is
    /// where the sound comes from when that is another address, as with torrents.
    #[test]
    #[ignore = "needs a video"]
    fn a_real_video_gets_in_time() {
        let setting = |name: &str| std::env::var(name).ok();
        let video = setting("SYNC_VIDEO").expect("SYNC_VIDEO is missing");
        let subtitles = PathBuf::from(setting("SYNC_SUBTITLES").expect("SYNC_SUBTITLES is missing"));
        let along = setting("SYNC_ALONG");
        let start: f64 = setting("SYNC_START").map_or(0.0, |start| start.parse().unwrap());

        let folder = tempfile::tempdir().unwrap();
        let extension = subtitles.extension().unwrap().to_str().unwrap().to_string();
        let right = sync::spoken_lines(&std::fs::read(&subtitles).unwrap(), &extension);
        let path = folder.path().join("moved").with_extension(&extension);
        let content = sync::apply(&std::fs::read(&subtitles).unwrap(), &extension, &Timing::shifted(7.5)).unwrap();
        std::fs::write(&path, &content).unwrap();

        let mpv = MpvHandle::new(None, folder.path()).unwrap();
        for (name, value) in [("vo", "null"), ("ao", "null"), ("start", &start.to_string())] {
            mpv.set_option(name, value).unwrap();
        }
        mpv.command(&["loadfile", &video]).unwrap();
        while mpv.property("time-pos").is_none() {
            std::thread::sleep(Duration::from_millis(50));
        }
        mpv.command(&["sub-add", path.to_str().unwrap(), "select"]).unwrap();
        let player = Player { mpv: Arc::new(Mutex::new(mpv)) };
        let stop = Arc::new(AtomicBool::new(false));
        let job = Job {
            downloaded: Box::new(|| vec![(0.0, 1.0)]),
            duration: player.number("duration").unwrap(),
            is_link: along.is_none() && video.starts_with("http"),
            source: Source { url: along.unwrap_or(video), track: player.ask(|mpv| mpv.property("aid")).unwrap() },
            player,
            stop: stop.clone(),
            path: path.clone(),
            lines: sync::spoken_lines(&content, &extension),
            extension: extension.clone(),
            content,
        };

        let started = Instant::now();
        let speech = Mutex::default();
        let mut share = 0.0;
        job.run(&speech, |status| {
            eprintln!("{:.0?}: {status:?}", started.elapsed());
            if !matches!(status, SyncStatus::Moved { .. }) {
                return;
            }
            let moved = sync::spoken_lines(&std::fs::read(&path).unwrap(), &extension);
            let in_time = moved.iter().filter(|line| right.iter().any(|right| (line.start - right.start).abs() < 0.25));
            share = in_time.count() as f64 / right.len() as f64;
            let shown = job.player.ask(shown_file) == Some(path.clone());
            eprintln!("{:.0?}: {:.0}% in time, still shown: {shown}", started.elapsed(), share * 100.0);
            // samples of a link never end
            stop.store(job.is_link, Ordering::Relaxed);
        });
        let played = job.player.number("time-pos").unwrap() - start;
        let stalled = started.elapsed().as_secs_f64() - played;
        eprintln!("done after {:.0?} with {:.0}s of sound", started.elapsed(), speech.lock().unwrap().heard());
        eprintln!("the player stalled for {stalled:.1}s");
        assert!(share > 0.9);
    }
}
