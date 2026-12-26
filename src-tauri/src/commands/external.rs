//! other programs: the browser, and video players the user prefers.

use magnolia_core::net;
use serde::Deserialize;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};

/// where players are installed that the PATH doesn't have. apps opened from the finder only get the
/// system's own programs in theirs.
#[cfg(target_os = "macos")]
const EXTRA_FOLDERS: &[&str] = &[
    "/opt/homebrew/bin",
    "/usr/local/bin",
    "/Applications/VLC.app/Contents/MacOS",
    "/Applications/mpv.app/Contents/MacOS",
];
#[cfg(target_os = "windows")]
const EXTRA_FOLDERS: &[&str] = &[r"C:\Program Files\VideoLAN\VLC", r"C:\Program Files (x86)\VideoLAN\VLC"];
#[cfg(target_os = "linux")]
const EXTRA_FOLDERS: &[&str] = &[];

#[derive(Debug, Clone, Copy, PartialEq, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Player {
    Mpv,
    Vlc,
    /// the program the user chose
    Custom,
}

#[tauri::command(async)]
pub fn check_external_player(player: Player, custom_path: String) -> bool {
    find_player(player, &custom_path).is_some()
}

#[tauri::command(async)]
pub fn open_in_external_player(
    player: Player,
    stream_url: String,
    title: String,
    custom_path: String,
) -> Result<(), String> {
    if !net::is_web_url(&stream_url) {
        return Err("only http and https links can be played".to_string());
    }
    let program = find_player(player, &custom_path).ok_or("this player isn't installed")?;
    launch(&mut player_command(player, &program, &stream_url, &title))
}

/// opens a web page in the user's browser.
#[tauri::command(async)]
pub fn open_external_url(url: String) -> Result<(), String> {
    if !net::is_web_url(&url) {
        return Err("only http and https links can be opened".to_string());
    }
    #[cfg(target_os = "macos")]
    let mut browser = Command::new("open");
    #[cfg(target_os = "linux")]
    let mut browser = Command::new("xdg-open");
    // "start" would run through a shell, where a link can hold more commands
    #[cfg(target_os = "windows")]
    let mut browser = Command::new("rundll32");
    #[cfg(target_os = "windows")]
    browser.arg("url.dll,FileProtocolHandler");
    launch(browser.arg(url))
}

fn find_player(player: Player, custom_path: &str) -> Option<PathBuf> {
    let name = match player {
        Player::Mpv => "mpv",
        Player::Vlc => "vlc",
        Player::Custom => custom_path.trim(),
    };
    if name.is_empty() {
        return None;
    }
    if Path::new(name).is_absolute() {
        // a mac app is a folder
        return Some(PathBuf::from(name)).filter(|path| path.exists());
    }
    let path = std::env::var_os("PATH").unwrap_or_default();
    let folders = std::env::split_paths(&path).chain(EXTRA_FOLDERS.iter().map(PathBuf::from));
    let file_name = if cfg!(windows) && Path::new(name).extension().is_none() {
        format!("{name}.exe")
    } else {
        name.to_string()
    };
    folders.map(|folder| folder.join(&file_name)).find(|program| program.is_file())
}

fn player_command(player: Player, program: &Path, url: &str, title: &str) -> Command {
    if program.is_dir() {
        let mut command = Command::new("open");
        command.arg("-a").arg(program).arg(url);
        return command;
    }
    let mut command = Command::new(program);
    match player {
        Player::Mpv => command.arg(format!("--title={title}")).arg("--force-window=immediate"),
        Player::Vlc => command.arg(format!("--meta-title={title}")),
        Player::Custom => &mut command,
    };
    command.arg(url);
    command
}

/// starts a program that goes on without us.
fn launch(command: &mut Command) -> Result<(), String> {
    #[cfg(target_os = "windows")]
    {
        use std::os::windows::process::CommandExt;
        const CREATE_NO_WINDOW: u32 = 0x0800_0000;
        command.creation_flags(CREATE_NO_WINDOW);
    }
    #[cfg(target_os = "linux")]
    crate::platform::linux::leave_appimage(command);
    // our own output goes through a pipe that closes with the app, and would take the program along
    command.stdin(Stdio::null()).stdout(Stdio::null()).stderr(Stdio::null());
    let mut child = command.spawn().map_err(|e| format!("failed to start the program: {e}"))?;
    // someone has to ask how it ended, or it stays around as a zombie
    std::thread::spawn(move || child.wait());
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_web_links_leave_the_app() {
        for url in ["file:///etc/passwd", "calc.exe", "https:", "javascript:alert(1)", "-a Calculator"] {
            assert!(open_external_url(url.to_string()).is_err(), "{url}");
        }
    }

    #[test]
    fn a_title_stays_one_argument() {
        let title = "Movie --script=/tmp/evil.lua";
        let command = player_command(Player::Mpv, Path::new("mpv"), "http://127.0.0.1/a", title);
        let args: Vec<_> = command.get_args().collect();
        assert_eq!(args, ["--title=Movie --script=/tmp/evil.lua", "--force-window=immediate", "http://127.0.0.1/a"]);
    }

    #[test]
    fn missing_players_are_not_found() {
        assert!(find_player(Player::Custom, " ").is_none());
        assert!(find_player(Player::Custom, "/nowhere/player").is_none());
        assert!(find_player(Player::Custom, "no-such-player").is_none());
    }
}
