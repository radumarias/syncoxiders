//! Logging fan-out and the in-app terminal buffer (design §4.9).
//!
//! One [`log::Log`] implementation forwards every record to the platform logger
//! (`env_logger` natively, the browser console on wasm) **and** pushes the records the user
//! is meant to see into a ring buffer that `app.rs` renders in the terminal bar. Engine and
//! node code therefore only ever calls `log::{info, debug, warn, error}` — no `println!`, no
//! `web_sys::console`.
//!
//! Buffer rule: every record at `Info` or more severe from **any** target, plus every `Debug`
//! record whose target starts with `p2p_transfer` (so iroh/quinn debug noise stays out while
//! this crate's credit, epoch, frame-size and path lines get in).
//!
//! The buffer is user-visible and copyable, so nothing secret may reach it: never log a
//! capability, and never `Debug`-print a value that transitively contains one.

use std::collections::VecDeque;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Mutex, OnceLock};

/// Lines kept in the terminal ring buffer.
pub const TERMINAL_CAPACITY: usize = 500;

/// Log targets of this crate get their `Debug` records into the terminal buffer.
const CRATE_TARGET: &str = "p2p_transfer";

/// The shared ring buffer behind the in-app terminal view.
pub type TerminalBuffer = Arc<Mutex<VecDeque<String>>>;

static TERMINAL: OnceLock<TerminalBuffer> = OnceLock::new();

/// Lines ever pushed into the terminal buffer. Bumped while holding the buffer's lock, so
/// under that lock the newest line is number `GENERATION` and the oldest kept line is
/// `GENERATION - len + 1`.
static GENERATION: AtomicU64 = AtomicU64::new(0);

/// How many lines have been logged to the terminal buffer so far. Cheap (no lock): a UI
/// that polls the buffer compares it with the last value it saw and skips the copy when
/// nothing new was logged.
pub fn terminal_generation() -> u64 {
    GENERATION.load(Ordering::Acquire)
}

/// The buffered lines logged after line number `after` (see [`terminal_generation`]),
/// each with its number, plus the number of the oldest line still buffered. Line numbers
/// start at 1 and are never reused, so a UI can key rows by them while old lines scroll
/// off, and copy only what is new.
pub fn terminal_lines_after(after: u64) -> (u64, Vec<(u64, String)>) {
    let terminal = terminal_buffer();
    let Ok(buffer) = terminal.lock() else {
        return (0, Vec::new());
    };
    let newest = GENERATION.load(Ordering::Acquire);
    let oldest = newest + 1 - buffer.len() as u64;
    let skip = after.saturating_add(1).saturating_sub(oldest) as usize;
    let lines = buffer
        .iter()
        .enumerate()
        .skip(skip)
        .map(|(index, line)| (oldest + index as u64, line.clone()))
        .collect();
    (oldest, lines)
}

/// Handle to the terminal ring buffer. Safe to call before [`init_logging`].
pub fn terminal_buffer() -> TerminalBuffer {
    TERMINAL
        .get_or_init(|| Arc::new(Mutex::new(VecDeque::with_capacity(TERMINAL_CAPACITY))))
        .clone()
}

/// Install the fan-out logger. Idempotent: a second call is a no-op.
pub fn init_logging() {
    #[cfg(not(target_arch = "wasm32"))]
    let (inner, inner_filter): (Box<dyn log::Log + Send + Sync>, log::LevelFilter) = {
        let logger = env_logger::Builder::from_default_env().build();
        let filter = logger.filter();
        (Box::new(logger), filter)
    };
    #[cfg(target_arch = "wasm32")]
    let (inner, inner_filter): (Box<dyn log::Log + Send + Sync>, log::LevelFilter) = (
        Box::new(ConsoleLogger(log::LevelFilter::Debug)),
        log::LevelFilter::Debug,
    );

    let fan_out = FanOut {
        inner,
        buffer: terminal_buffer(),
    };
    // The buffer needs `Debug` records from this crate, so the global max level must not cut
    // them off even when the platform logger asked for less.
    let max_level = inner_filter.max(log::LevelFilter::Debug);
    if log::set_boxed_logger(Box::new(fan_out)).is_ok() {
        log::set_max_level(max_level);
    }
}

/// The browser console, one method per level so devtools filters work. Independent of any
/// UI framework, so the egui and Dioxus builds log the same way.
#[cfg(target_arch = "wasm32")]
struct ConsoleLogger(log::LevelFilter);

#[cfg(target_arch = "wasm32")]
impl log::Log for ConsoleLogger {
    fn enabled(&self, metadata: &log::Metadata<'_>) -> bool {
        metadata.level() <= self.0
    }

    fn log(&self, record: &log::Record<'_>) {
        if !self.enabled(record.metadata()) {
            return;
        }
        let line =
            wasm_bindgen::JsValue::from_str(&format!("[{}] {}", record.target(), record.args()));
        match record.level() {
            log::Level::Error => web_sys::console::error_1(&line),
            log::Level::Warn => web_sys::console::warn_1(&line),
            log::Level::Info => web_sys::console::info_1(&line),
            log::Level::Debug => web_sys::console::debug_1(&line),
            log::Level::Trace => web_sys::console::log_1(&line),
        }
    }

    fn flush(&self) {}
}

struct FanOut {
    inner: Box<dyn log::Log + Send + Sync>,
    buffer: TerminalBuffer,
}

/// Whether this record belongs in the user-visible terminal buffer (design §4.9, m-f).
fn wants_buffer(metadata: &log::Metadata<'_>) -> bool {
    metadata.level() <= log::Level::Info
        || (metadata.level() == log::Level::Debug && metadata.target().starts_with(CRATE_TARGET))
}

impl log::Log for FanOut {
    fn enabled(&self, metadata: &log::Metadata<'_>) -> bool {
        self.inner.enabled(metadata) || wants_buffer(metadata)
    }

    fn log(&self, record: &log::Record<'_>) {
        // Both loggers installed here re-check `enabled` inside their own `log`, and the max
        // level is forced up to `Debug` for the terminal buffer — so guarding this call would
        // run the same directive match twice for every debug record iroh emits.
        self.inner.log(record);
        if wants_buffer(record.metadata()) {
            // Expand the record's arguments before taking the lock: formatting can be
            // arbitrarily expensive and must not block every other thread that logs.
            let line = format!("[{}] {}", record.level(), record.args());
            if let Ok(mut buffer) = self.buffer.lock() {
                push_line(&mut buffer, line);
            }
        }
    }

    fn flush(&self) {
        self.inner.flush();
    }
}

/// Append to the ring buffer and count the line. The caller holds the buffer's lock.
fn push_line(buffer: &mut VecDeque<String>, line: String) {
    while buffer.len() >= TERMINAL_CAPACITY {
        buffer.pop_front();
    }
    buffer.push_back(line);
    GENERATION.fetch_add(1, Ordering::Release);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn local_test_terminal_lines_are_numbered_and_read_incrementally() {
        // The buffer is process-wide and other tests log into it, so hold the lock while
        // pushing and then look only at the lines this test added.
        let before = {
            let terminal = terminal_buffer();
            let mut buffer = terminal.lock().unwrap();
            let before = terminal_generation();
            for n in 0..3 {
                push_line(&mut buffer, format!("numbered {n}"));
            }
            before
        };
        let (_, lines) = terminal_lines_after(before);
        let ours: Vec<_> = lines.iter().take(3).cloned().collect();
        assert_eq!(
            ours,
            [
                (before + 1, "numbered 0".to_string()),
                (before + 2, "numbered 1".to_string()),
                (before + 3, "numbered 2".to_string()),
            ]
        );
        // Asking from the newest line on returns only what came later.
        let (_, later) = terminal_lines_after(before + 3);
        assert!(later.iter().all(|(seq, _)| *seq > before + 3));

        // Past capacity the oldest lines scroll off but keep their numbering.
        let newest = {
            let terminal = terminal_buffer();
            let mut buffer = terminal.lock().unwrap();
            for n in 0..TERMINAL_CAPACITY + 7 {
                push_line(&mut buffer, format!("filler {n}"));
            }
            terminal_generation()
        };
        let (oldest, all) = terminal_lines_after(0);
        assert!(all.len() <= TERMINAL_CAPACITY);
        assert_eq!(all.first().map(|(seq, _)| *seq), Some(oldest));
        assert!(oldest > before + 3, "our numbered lines scrolled off");
        assert!(all.windows(2).all(|pair| pair[1].0 == pair[0].0 + 1));
        assert!(all
            .iter()
            .any(|(seq, line)| *seq == newest && line.starts_with("filler")));
    }
}
