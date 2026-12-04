//! The status bar and log terminal for advanced users: the web counterpart of egui's
//! "Terminal Output" panel. Collapsed, it shows the latest log line; expanded, the build
//! and every line in `p2p_transfer::logging`'s ring buffer, following new lines while the
//! reader is at the bottom.
//!
//! The buffer has no change notification, so the bar polls `terminal_generation` (every
//! second collapsed, twice a second open) and copies only lines logged since the last poll.
//! Nothing secret reaches the buffer (see `logging.rs`; `sessions` has a test for share
//! links and capabilities), so Copy logs is safe.

use dioxus::prelude::*;
use p2p_transfer::i18n::Msg;

use super::{near_bottom, scroll_to_bottom, CopyButton};

const LOG_LINES_ID: &str = "log-lines";
const LOG_PANEL_ID: &str = "log-panel";

/// Whether the log terminal is open. Provided by the app so other screens (Diagnostics)
/// can open it.
#[derive(Clone, Copy)]
pub struct LogPanel {
    open: Signal<bool>,
}

impl LogPanel {
    /// Open the panel and bring it into view.
    pub fn show(self) {
        let mut open = self.open;
        open.set(true);
        spawn(async move {
            // After the open panel rendered.
            gloo_timers::future::TimeoutFuture::new(0).await;
            if let Some(panel) = web_sys::window()
                .and_then(|w| w.document())
                .and_then(|d| d.get_element_by_id(LOG_PANEL_ID))
            {
                panel.scroll_into_view();
            }
        });
    }
}

pub fn use_log_panel_provider() -> LogPanel {
    use_context_provider(|| LogPanel {
        open: Signal::new(false),
    })
}

pub fn use_log_panel() -> LogPanel {
    use_context::<LogPanel>()
}

/// Lines as shown: each with its number from `logging`, which never changes, so rows keep
/// their keys while old lines scroll off the capped buffer.
type Lines = Vec<(u64, String)>;

/// Mirror the buffer into `lines`, copying only what was logged since the last call. When
/// nothing was logged (the generation did not move) this takes no lock and copies nothing.
fn refresh(mut lines: Signal<Lines>) {
    let seen = lines.peek().last().map_or(0, |(seq, _)| *seq);
    if p2p_transfer::logging::terminal_generation() == seen {
        return;
    }
    let (oldest, new) = p2p_transfer::logging::terminal_lines_after(seen);
    let mut lines = lines.write();
    lines.retain(|(seq, _)| *seq >= oldest);
    lines.extend(new);
}

#[component]
pub fn LogBar() -> Element {
    let panel = use_log_panel();
    let mut open = panel.open;
    let lines = use_signal(Lines::new);
    let mut pinned = use_hook(|| CopyValue::new(true));

    use_future(move || async move {
        loop {
            refresh(lines);
            let wait = if *open.peek() { 500 } else { 1_000 };
            gloo_timers::future::TimeoutFuture::new(wait).await;
        }
    });
    // Opening (here or from Diagnostics) starts at the end.
    use_effect(move || {
        if open() {
            pinned.set(true);
            refresh(lines);
            scroll_to_bottom(LOG_LINES_ID);
        }
    });
    // Follow the newest line. Keyed on its number, not the count: at capacity the count
    // stays put while lines keep arriving.
    let newest = use_memo(move || lines.read().last().map(|(seq, _)| *seq));
    use_effect(move || {
        let _ = newest();
        if *pinned.peek() {
            scroll_to_bottom(LOG_LINES_ID);
        }
    });

    let is_open = open();
    let lines = lines.read();
    rsx! {
        details { id: LOG_PANEL_ID, class: "logbar", open: is_open,
            summary {
                // Controlled: the signal decides, so Diagnostics can open it too.
                onclick: move |event| {
                    event.prevent_default();
                    let next = !*open.peek();
                    open.set(next);
                },
                span { class: "logbar-title mono", if is_open { "▼ Terminal output >_" } else { "▲ Terminal output >_" } }
                if !is_open {
                    span { class: "logbar-last mono", aria_hidden: "true",
                        {lines.last().map_or(Msg::NoLogsYet.text(), |(_, line)| line.as_str()).to_string()}
                    }
                }
            }
            if is_open {
                div { class: "logbar-body",
                    p { class: "meta", {Msg::BuildLabel.with(&[("label", &p2p_transfer::BUILD_LABEL)])} }
                    p { class: "meta", {Msg::BuildCommitTime.with(&[("time", &p2p_transfer::BUILD_COMMITTED_AT)])} }
                    ol {
                        id: LOG_LINES_ID,
                        class: "log-lines mono",
                        tabindex: "0",
                        aria_label: "Log lines",
                        onscroll: move |_| {
                            let at_end = near_bottom(LOG_LINES_ID);
                            if *pinned.peek() != at_end {
                                pinned.set(at_end);
                            }
                        },
                        if lines.is_empty() {
                            li { class: "muted", {Msg::NoLogsYet.text()} }
                        }
                        for (seq, line) in lines.iter() {
                            li { key: "{seq}", {line.clone()} }
                        }
                    }
                    div { class: "actions",
                        CopyButton { text: lines.iter().map(|(_, line)| line.as_str()).collect::<Vec<_>>().join("\n"), label: "Copy logs", class: "outline small" }
                    }
                }
            }
        }
    }
}
