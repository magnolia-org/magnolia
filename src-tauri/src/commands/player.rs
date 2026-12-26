//! controls of the video player. the page never talks to mpv directly, since some of its commands
//! and options run other programs or write files.

use magnolia_core::net;
use serde::{Deserialize, Serialize};
use std::path::Path;
use tauri::State;

use super::CoreState;
use crate::mpv::{MpvHandle, SharedMpv};
use crate::subtitle_sync::SubtitleSync;

/// the options the page may change, all of them about how things look and sound.
const PAGE_OPTIONS: &[&str] = &[
    "audio-channels",
    "cscale",
    "dscale",
    "mute",
    "scale",
    "speed",
    "sub-ass-override",
    "sub-back-color",
    "sub-bold",
    "sub-border-color",
    "sub-border-size",
    "sub-border-style",
    "sub-color",
    "sub-delay",
    "sub-font",
    "sub-font-size",
    "sub-margin-y",
    "sub-outline-color",
    "sub-outline-size",
    "sub-shadow-offset",
    "sws-scaler",
    "volume",
    "zimg-scaler",
];

/// mpv can take a while to answer, so it is never asked on a thread that others wait for.
async fn with_mpv(
    mpv: State<'_, SharedMpv>,
    action: impl FnOnce(&MpvHandle) -> Result<(), String> + Send + 'static,
) -> Result<(), String> {
    let mpv = mpv.inner().clone();
    tokio::task::spawn_blocking(move || {
        let mpv = mpv.lock().map_err(|e| e.to_string())?;
        action(&mpv)
    })
    .await
    .map_err(|e| e.to_string())?
}

/// which tracks a video starts with. changing them right after it started would stop it until the
/// next piece of a torrent arrives, since mpv has to read the video again.
#[derive(Deserialize)]
pub struct FirstTracks {
    audio_language: Option<String>,
    subtitle_track: Option<i64>,
    subtitle_language: Option<String>,
}

/// plays from `resume_position`, in seconds.
#[tauri::command]
pub async fn play_video(
    core: CoreState<'_>,
    mpv: State<'_, SharedMpv>,
    sync: State<'_, SubtitleSync>,
    url: String,
    resume_position: Option<f64>,
    tracks: FirstTracks,
) -> Result<(), String> {
    if !net::is_web_url(&url) {
        return Err("only http and https links can be played".to_string());
    }
    sync.stop();
    log::info!("playing {}", net::without_secrets(&url));
    core.downloads.yield_to_stream(!core.torrents.serves(&url));
    with_mpv(mpv, move |mpv| {
        // opening right at the position saves loading the start of the file. it is set as an option
        // because loadfile takes its options in a different place in every other mpv version
        let start = match resume_position {
            Some(seconds) if seconds > 0.0 => format!("{seconds:.3}"),
            _ => "none".to_string(),
        };
        mpv.set_option("start", &start)?;
        let subtitle_track = tracks.subtitle_track.map_or("auto".to_string(), |id| id.to_string());
        mpv.set_option("aid", "auto")?;
        mpv.set_option("sid", &subtitle_track)?;
        mpv.set_option("alang", &tracks.audio_language.unwrap_or_default())?;
        mpv.set_option("slang", &tracks.subtitle_language.unwrap_or_default())?;
        mpv.command(&["loadfile", &url, "replace"])?;
        mpv.set_option("pause", "no")
    })
    .await
}

#[tauri::command]
pub async fn stop_video(
    core: CoreState<'_>,
    mpv: State<'_, SharedMpv>,
    sync: State<'_, SubtitleSync>,
) -> Result<(), String> {
    sync.stop();
    core.downloads.yield_to_stream(false);
    core.torrents.stop_playing().await;
    with_mpv(mpv, |mpv| mpv.command(&["stop"])).await
}

/// playing starts over when the video has ended.
#[tauri::command]
pub async fn set_paused(mpv: State<'_, SharedMpv>, paused: bool) -> Result<(), String> {
    with_mpv(mpv, move |mpv| {
        if !paused && has_ended(mpv) {
            return seek(mpv, 0.0);
        }
        mpv.set_option("pause", if paused { "yes" } else { "no" })
    })
    .await
}

#[tauri::command]
pub async fn seek_video(mpv: State<'_, SharedMpv>, seconds: f64) -> Result<(), String> {
    with_mpv(mpv, move |mpv| seek(mpv, seconds)).await
}

fn seek(mpv: &MpvHandle, seconds: f64) -> Result<(), String> {
    let had_ended = has_ended(mpv);
    // negative positions count from the end
    mpv.command(&["seek", &seconds.max(0.0).to_string(), "absolute"])?;
    if had_ended {
        // mpv pauses on the last picture
        mpv.set_option("pause", "no")?;
    }
    Ok(())
}

fn has_ended(mpv: &MpvHandle) -> bool {
    mpv.property("eof-reached").as_deref() == Some("yes")
}

#[derive(Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum TrackKind {
    Audio,
    Subtitles,
}

/// no `id` turns the kind of track off.
#[tauri::command]
pub async fn select_track(mpv: State<'_, SharedMpv>, kind: TrackKind, id: Option<i64>) -> Result<(), String> {
    let option = match kind {
        TrackKind::Audio => "aid",
        TrackKind::Subtitles => "sid",
    };
    let track = id.map_or("no".to_string(), |id| id.to_string());
    with_mpv(mpv, move |mpv| mpv.set_option(option, &track)).await
}

/// loads a subtitle file and shows it, without the ads in it.
#[tauri::command]
pub async fn add_subtitle_file(
    core: CoreState<'_>,
    mpv: State<'_, SharedMpv>,
    path: String,
) -> Result<(), String> {
    // mpv would also take a url, or one of its own pseudo links
    if !Path::new(&path).is_absolute() || !Path::new(&path).is_file() {
        return Err("this subtitle file doesn't exist".to_string());
    }
    let path = core.subtitle_downloads.copy_for_player(Path::new(&path));
    with_mpv(mpv, move |mpv| mpv.command(&["sub-add", &path.to_string_lossy(), "select"])).await
}

#[tauri::command]
pub async fn set_player_option(mpv: State<'_, SharedMpv>, name: String, value: String) -> Result<(), String> {
    if !PAGE_OPTIONS.contains(&name.as_str()) {
        return Err(format!("the page can't change {name}"));
    }
    with_mpv(mpv, move |mpv| mpv.set_option(&name, &value)).await
}

/// what draws the video.
#[derive(Serialize)]
pub struct VideoRenderer {
    renderer: &'static str,
    /// only known with opengl
    gpu: Option<String>,
    /// none when the cpu decodes
    hwdec: Option<String>,
}

/// only interesting on linux, where there are several.
#[cfg(target_os = "linux")]
#[tauri::command(async)]
pub fn get_video_renderer(mpv: State<'_, SharedMpv>) -> Option<VideoRenderer> {
    use crate::mpv::gtk_video;
    let (renderer, gpu) = match gtk_video::backend() {
        None => ("Native (Wayland)", None),
        Some(gtk_video::Backend::Software) => ("Software", None),
        Some(gtk_video::Backend::OpenGl) => ("OpenGL", gtk_video::gl_renderer_name()),
    };
    let hwdec = mpv.lock().ok()?.property("hwdec-current").filter(|decoder| !decoder.is_empty() && decoder != "no");
    Some(VideoRenderer { renderer, gpu, hwdec })
}

#[cfg(not(target_os = "linux"))]
#[tauri::command]
pub fn get_video_renderer() -> Option<VideoRenderer> {
    None
}

/// which scalers can be chosen: "gpu" for mpv's own, "sw" for those on the cpu. none where the
/// platform does the scaling.
#[tauri::command]
pub fn get_scaling_mode() -> Option<&'static str> {
    #[cfg(target_os = "linux")]
    {
        use crate::mpv::gtk_video::{backend, Backend};
        backend().map(|backend| if backend == Backend::Software { "sw" } else { "gpu" })
    }
    #[cfg(not(target_os = "linux"))]
    None
}
