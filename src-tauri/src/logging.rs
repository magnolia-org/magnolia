//! log files of the backend and the page, for bug reports. the terminal shows the backend's too.

use std::fs::{self, File, OpenOptions};
use std::io::{self, IsTerminal, Write};
use std::path::{Path, PathBuf};
use std::sync::{Mutex, OnceLock};

const MAX_LINE_LENGTH: usize = 1000;
const KEPT_SESSIONS: usize = 3;
const BACKEND_SUFFIX: &str = "_backend.log";
const PAGE_SUFFIX: &str = "_frontend.log";

static BACKEND_LOG: OnceLock<Mutex<File>> = OnceLock::new();
static PAGE_LOG: OnceLock<Mutex<File>> = OnceLock::new();

/// starts printing what the backend logs. RUST_LOG picks what that is.
pub fn init() {
    // librqbit reports every peer that comes and goes
    let filter = tracing_subscriber::EnvFilter::try_from_default_env()
        .unwrap_or_else(|_| tracing_subscriber::EnvFilter::new("info,librqbit=warn"));
    let _ = tracing_subscriber::fmt()
        .with_env_filter(filter)
        .with_ansi(cfg!(unix) && io::stdout().is_terminal())
        .with_writer(|| BackendWriter)
        .try_init();

    // panics on other threads would leave no trace
    let default_hook = std::panic::take_hook();
    std::panic::set_hook(Box::new(move |info| {
        log::error!("panic: {info}\n{}", std::backtrace::Backtrace::force_capture());
        default_hook(info);
    }));
}

/// also saves everything from here on, as a new session.
pub fn save_to(dir: &Path) -> io::Result<()> {
    fs::create_dir_all(dir)?;
    let started = jiff::ZonedDateTime::now().strftime("%Y%m%d_%H%M%S").to_string();
    let _ = BACKEND_LOG.set(open_log(dir, &started, BACKEND_SUFFIX)?);
    let _ = PAGE_LOG.set(open_log(dir, &started, PAGE_SUFFIX)?);
    remove_old_logs(dir)?;

    // losing the last lines before a crash is the price of the pipes, so they can be turned off
    #[cfg(unix)]
    if std::env::var_os("MAGNOLIA_NO_LOG_CAPTURE").is_none() {
        capture(libc::STDOUT_FILENO, "STDOUT")?;
        capture(libc::STDERR_FILENO, "STDERR")?;
    }
    Ok(())
}

/// a line the page logged.
#[tauri::command(async)]
pub fn log_message(level: String, message: String) {
    write_line(&PAGE_LOG, &level, &message);
}

fn open_log(dir: &Path, started: &str, suffix: &str) -> io::Result<Mutex<File>> {
    OpenOptions::new().create(true).append(true).open(dir.join(format!("{started}{suffix}"))).map(Mutex::new)
}

fn remove_old_logs(dir: &Path) -> io::Result<()> {
    for suffix in [BACKEND_SUFFIX, PAGE_SUFFIX] {
        let mut logs: Vec<PathBuf> = fs::read_dir(dir)?
            .filter_map(|entry| Some(entry.ok()?.path()))
            .filter(|path| path.to_string_lossy().ends_with(suffix))
            .collect();
        // the names start with the date
        logs.sort();
        for old in logs.iter().rev().skip(KEPT_SESSIONS) {
            fs::remove_file(old)?;
        }
    }
    Ok(())
}

fn write_line(log: &OnceLock<Mutex<File>>, source: &str, line: &str) {
    let Some(Ok(mut file)) = log.get().map(Mutex::lock) else { return };
    let time = jiff::ZonedDateTime::now().strftime("%Y-%m-%d %H:%M:%S%.3f");
    let _ = writeln!(file, "[{time}] [{source}] {}", shorten(line));
}

fn shorten(line: &str) -> String {
    if line.len() <= MAX_LINE_LENGTH {
        return line.to_string();
    }
    let kept = &line[..line.floor_char_boundary(MAX_LINE_LENGTH)];
    format!("{kept}... ({} more bytes)", line.len() - kept.len())
}

struct BackendWriter;

impl Write for BackendWriter {
    fn write(&mut self, text: &[u8]) -> io::Result<usize> {
        let _ = io::stdout().write_all(text);
        // apps have no stdout on windows, so there is nothing to capture
        #[cfg(windows)]
        if let Some(Ok(mut file)) = BACKEND_LOG.get().map(Mutex::lock) {
            let _ = file.write_all(text);
        }
        Ok(text.len())
    }

    fn flush(&mut self) -> io::Result<()> {
        let _ = io::stdout().flush();
        Ok(())
    }
}

/// native libraries print directly, so whatever goes to `fd` is copied into the log on its way.
#[cfg(unix)]
fn capture(fd: libc::c_int, source: &'static str) -> io::Result<()> {
    use std::io::{BufRead, BufReader};
    use std::os::fd::{AsRawFd, BorrowedFd};

    // SAFETY: 1 and 2 are open for as long as the app runs
    let mut terminal = File::from(unsafe { BorrowedFd::borrow_raw(fd) }.try_clone_to_owned()?);
    let (reader, writer) = io::pipe()?;
    // SAFETY: both are open, and `fd` keeps its own copy of the writer
    if unsafe { libc::dup2(writer.as_raw_fd(), fd) } < 0 {
        return Err(io::Error::last_os_error());
    }

    std::thread::Builder::new().name("log-capture".into()).spawn(move || {
        let mut reader = BufReader::new(reader);
        let mut line = Vec::new();
        while reader.read_until(b'\n', &mut line).is_ok_and(|length| length > 0) {
            let _ = terminal.write_all(&line);
            write_line(&BACKEND_LOG, source, String::from_utf8_lossy(&line).trim_end());
            line.clear();
        }
    })?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn long_lines_are_cut_between_letters() {
        assert_eq!(shorten("short"), "short");
        // every letter takes three bytes, so the limit falls inside one
        let cut = shorten(&"花".repeat(400));
        assert!(cut.starts_with(&"花".repeat(333)) && cut.ends_with("... (201 more bytes)"), "{cut}");
    }

    #[test]
    fn only_the_newest_sessions_are_kept() {
        let dir = tempfile::tempdir().unwrap();
        for day in 1..=5 {
            fs::write(dir.path().join(format!("2026010{day}_000000{PAGE_SUFFIX}")), "").unwrap();
        }
        remove_old_logs(dir.path()).unwrap();
        let mut left: Vec<_> = fs::read_dir(dir.path()).unwrap().map(|file| file.unwrap().file_name()).collect();
        left.sort();
        assert_eq!(left, ["20260103_000000_frontend.log", "20260104_000000_frontend.log", "20260105_000000_frontend.log"]);
    }
}
