//! In-process log buffer plus a file sink.
//!
//! Release builds run under `windows_subsystem = "windows"`, so there is no
//! console to print to — everything goes to `ive-rs.log` next to the exe and to
//! a bounded in-memory ring that the UI's 日志 page renders.

use std::collections::VecDeque;
use std::io::Write;
use std::path::PathBuf;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Mutex, OnceLock};

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Level {
    Info,
    Warn,
}

impl Level {
    pub fn tag(self) -> &'static str {
        match self {
            Level::Info => "INFO",
            Level::Warn => "WARN",
        }
    }
}

#[derive(Clone)]
pub struct Line {
    pub at: String,
    pub level: Level,
    pub text: String,
}

impl Line {
    pub fn render(&self) -> String {
        format!("{} {} {}", self.at, self.level.tag(), self.text)
    }
}

const CAPACITY: usize = 800;

static BUFFER: OnceLock<Mutex<VecDeque<Line>>> = OnceLock::new();
static PATH: OnceLock<PathBuf> = OnceLock::new();
static SINK: OnceLock<Mutex<Option<std::fs::File>>> = OnceLock::new();
static REVISION: AtomicU64 = AtomicU64::new(0);

fn buffer() -> &'static Mutex<VecDeque<Line>> {
    BUFFER.get_or_init(|| Mutex::new(VecDeque::with_capacity(CAPACITY)))
}

/// Points the file sink at `path` (truncating whatever was there).
pub fn init(path: PathBuf) {
    let file = std::fs::OpenOptions::new()
        .create(true)
        .write(true)
        .truncate(true)
        .open(&path)
        .ok();
    let _ = SINK.set(Mutex::new(file));
    let _ = PATH.set(path.clone());
    write(Level::Info, &format!("日志已启动 · {}", path.display()));
}

fn clock() -> String {
    let unix = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_secs() as i64)
        .unwrap_or(0);
    let full = format_unix(unix);
    // "YYYY-MM-DD HH:MM:SS" -> "HH:MM:SS"
    full.rsplit(' ').next().unwrap_or(&full).to_string()
}

pub fn format_unix(unix: i64) -> String {
    let days = unix.div_euclid(86_400);
    let secs = unix.rem_euclid(86_400);
    let (year, month, day) = civil_from_days(days);
    format!(
        "{year:04}-{month:02}-{day:02} {:02}:{:02}:{:02}",
        secs / 3600,
        (secs % 3600) / 60,
        secs % 60
    )
}

/// Howard Hinnant's `civil_from_days`.
fn civil_from_days(days: i64) -> (i64, u32, u32) {
    let z = days + 719_468;
    let era = if z >= 0 { z } else { z - 146_096 } / 146_097;
    let doe = z - era * 146_097;
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let y = yoe + era * 400;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = (doy - (153 * mp + 2) / 5 + 1) as u32;
    let m = if mp < 10 { mp + 3 } else { mp - 9 } as u32;
    (if m <= 2 { y + 1 } else { y }, m, d)
}

pub fn write(level: Level, text: &str) {
    let at = clock();
    let line = Line {
        at: at.clone(),
        level,
        text: text.to_string(),
    };

    let mut published = false;
    if let Ok(mut buffer) = buffer().lock() {
        if buffer.len() == CAPACITY {
            buffer.pop_front();
        }
        buffer.push_back(line.clone());
        published = true;
    }

    if let Some(sink) = SINK.get() {
        if let Ok(mut guard) = sink.lock() {
            if let Some(file) = guard.as_mut() {
                let _ = writeln!(file, "{}", line.render());
                let _ = file.flush();
            }
        }
    }

    // Bump only after the ring contains the line, so a poll that sees the new
    // revision can snapshot it immediately.
    if published {
        REVISION.fetch_add(1, Ordering::Relaxed);
    }

    // Debug builds keep the console output for quick iteration.
    #[cfg(debug_assertions)]
    println!("{}", line.render());
}

/// Newest last; the caller decides how many to show.
pub fn snapshot(limit: usize) -> Vec<Line> {
    let Ok(buffer) = buffer().lock() else {
        return Vec::new();
    };
    let skip = buffer.len().saturating_sub(limit);
    buffer.iter().skip(skip).cloned().collect()
}

pub fn clear() {
    if let Ok(mut buffer) = buffer().lock() {
        buffer.clear();
        REVISION.fetch_add(1, Ordering::Relaxed);
    }
}

/// Monotonic counter for UI polling; changes whenever the ring may have changed.
pub fn revision() -> u64 {
    REVISION.load(Ordering::Relaxed)
}

#[macro_export]
macro_rules! logln {
    ($($arg:tt)*) => {
        $crate::log::write($crate::log::Level::Info, &format!($($arg)*))
    };
}

#[macro_export]
macro_rules! logwarn {
    ($($arg:tt)*) => {
        $crate::log::write($crate::log::Level::Warn, &format!($($arg)*))
    };
}

/// Current log file path, if `init` ran.
pub fn path() -> Option<PathBuf> {
    PATH.get().cloned()
}

/// Copies the whole log file to `target`. Falls back to writing the in-memory
/// ring when the file is unavailable, so the button always produces something.
pub fn export(target: &std::path::Path) -> std::io::Result<usize> {
    if let Some(source) = path() {
        if source.exists() {
            let bytes = std::fs::copy(&source, target)?;
            return Ok(bytes as usize);
        }
    }
    let lines = snapshot(usize::MAX);
    let mut text = String::new();
    for line in &lines {
        text.push_str(&line.render());
        text.push('\n');
    }
    std::fs::write(target, text.as_bytes())?;
    Ok(text.len())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn revision_advances_with_ring_writes() {
        let before = revision();
        let marker = format!("log-revision-{}", std::process::id());
        write(Level::Info, &marker);
        assert!(revision() > before);
        assert!(snapshot(usize::MAX).iter().any(|line| line.text == marker));
    }
}
