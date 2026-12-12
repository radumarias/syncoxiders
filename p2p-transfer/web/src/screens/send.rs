//! Send (#68): the files being shared, the link, and who is downloading. One component tree
//! for every width:
//!
//! - phones: the link card comes first (it is what the user needs), the file list folds away
//!   once the link is ready, Share opens the system share sheet, and Stop sharing is pinned
//!   above the tab bar (`var(--frame-bottom)`).
//! - wide main area (`@container frame-main`): files on the left, link on the right.
//!
//! The link card is first in the DOM on purpose: keyboard and screen reader users reach the
//! link before the file list at every width, and CSS only moves it visually on wide screens.
//!
//! Copy link is the one primary (blue) button once the link is ready: `oxfer-agent.mjs send`
//! finds it by colour at desktop width. On phones CSS makes Share look primary instead.

use std::collections::HashMap;
use std::fmt::Write as _;

use dioxus::prelude::*;
use p2p_transfer::protocol::FileMeta;
use p2p_transfer::sessions::text::{self, format_size, LINK_WARNING};
use p2p_transfer::sessions::{Intent, LinkState, SendIntent, SendSnapshot, WakeLock};
use qrcodegen::{QrCode, QrCodeEcc};
use wasm_bindgen::JsValue;

use super::{
    CopyButton, ErrorText, FrameIcon, Icon, PickButton, Pill, Progress, TransferAttention,
};
use crate::core::use_core;

#[component]
pub fn Send() -> Element {
    let core = use_core();
    let snap = core.snap();
    let snap = snap.read();
    let send = &snap.send;
    let wake_lock = snap.wake_lock;

    if send.files.is_empty() && send.preparing.is_empty() {
        return rsx! {
            section { class: "card send-start", aria_labelledby: "send-title",
                div { class: "title-row",
                    h1 { id: "send-title", "Send a file" }
                    Pill { text: "ENCRYPTED" }
                }
                p { "Pick one or more files. You get a link to send to the person you choose." }
                p { class: "muted send-drop-hint", "You can also drop files anywhere on this page." }
                PickButton { class: "wide", "Choose files" }
                if let Some(error) = &send.error {
                    ErrorText { text: text::humanize(error) }
                }
            }
        };
    }

    rsx! {
        div { class: "send",
            div { class: "title-row send-head",
                h1 { id: "send-title", "Send a file" }
                Pill { text: "ENCRYPTED" }
            }
            div { class: "send-layout",
                div { class: "send-side",
                    LinkCard { send: send.clone(), wake_lock }
                    if send.serving() {
                        TransferAttention { sender: true, awaiting_save: false, wake_lock }
                    }
                }
                FilesCard { send: send.clone() }
            }
            if !send.peers.is_empty() {
                Peers { send: send.clone() }
            }
            if let Some(error) = &send.error {
                ErrorText { text: text::humanize(error) }
            }
            if send.sharing {
                div { class: "send-actions",
                    button {
                        r#type: "button",
                        class: "button outline danger wide",
                        onclick: move |_| core.dispatch(Intent::Send(SendIntent::StopSharing)),
                        "Stop sharing"
                    }
                }
            }
        }
    }
}

/// The link, how to pass it on, and the always-visible status (waiting or live, connection
/// path, screen kept awake).
#[component]
fn LinkCard(send: SendSnapshot, wake_lock: WakeLock) -> Element {
    let core = use_core();
    let body = match &send.link {
        LinkState::Ready(link) => {
            let url = link.as_str().to_string();
            let shareable = share_supported();
            let agent_prompt = text::send_agent_prompt(&url);
            rsx! {
                p { class: "muted", "Send this link to the person you chose." }
                QrLink { url: url.clone() }
                label { r#for: "share-link", class: "visually-hidden", "Share link" }
                input { id: "share-link", class: "mono send-link-input", readonly: true, value: url.clone() }
                div { class: "send-link-actions",
                    if shareable {
                        ShareButton { url: url.clone() }
                    }
                    CopyButton { text: url.clone(), class: "primary send-copy" }
                    CopyButton { text: agent_prompt, label: "Copy for agent", class: "outline" }
                }
                StatusPills { send: send.clone(), wake_lock }
                p { class: "warn", {LINK_WARNING} }
            }
        }
        LinkState::Preparing | LinkState::Binding => rsx! {
            p { role: "status", class: "busy", "Getting your link ready…" }
        },
        LinkState::Failed => rsx! {
            button {
                r#type: "button",
                class: "button primary",
                onclick: move |_| core.dispatch(Intent::Send(SendIntent::RetrySharing)),
                "Try again"
            }
        },
        LinkState::Idle => return rsx! {},
    };
    rsx! {
        section { class: "card send-link", aria_labelledby: "send-link-title",
            h2 { id: "send-link-title", "Send this link" }
            {body}
        }
    }
}

/// Waiting for a receiver or live (with the live connection's path), and the wake lock.
#[component]
fn StatusPills(send: SendSnapshot, wake_lock: WakeLock) -> Element {
    let live = send
        .peers
        .iter()
        .find(|peer| !peer.progress.phase.is_terminal());
    let (wake, wake_tone) = match wake_lock {
        WakeLock::Active => ("Screen kept awake", "ok"),
        WakeLock::Requesting => ("Waking the screen…", "muted"),
        _ => ("Screen may sleep", "warn"),
    };
    rsx! {
        ul { class: "send-pills", aria_label: "Sharing status",
            if let Some(peer) = live {
                li { span { class: "pill send-pill ok", "Live" } }
                li { span { class: "pill send-pill", {text::path_badge(&peer.progress.phase, peer.progress.path)} } }
            } else {
                li { span { class: "pill send-pill neutral", "Waiting for receiver" } }
            }
            li { span { class: "pill send-pill {wake_tone}", {wake} } }
        }
    }
}

/// Native share sheet (phones, some desktops). Shown only where the browser has one; Copy
/// link stays next to it either way, and stays the primary button (see the module docs).
#[component]
fn ShareButton(url: String) -> Element {
    let core = use_core();
    rsx! {
        button {
            r#type: "button",
            class: "button outline send-share",
            onclick: move |_| {
                // Called inside the click: the share sheet needs this user gesture.
                if let Some(promise) = share_link(&url) {
                    spawn(async move {
                        // Rejected when the user closes the sheet; nothing to show then.
                        let _ = wasm_bindgen_futures::JsFuture::from(promise).await;
                    });
                } else {
                    core.report("this browser would not open the share menu; use Copy link".into());
                }
            },
            FrameIcon { icon: Icon::Share }
            span { "Share link" }
        }
    }
}

/// `navigator.share` exists here.
fn share_supported() -> bool {
    web_sys::window()
        .and_then(|w| js_sys::Reflect::get(&w.navigator(), &JsValue::from_str("share")).ok())
        .is_some_and(|share| share.is_function())
}

/// Open the share sheet for `url`. Only call it after [`share_supported`]: browsers without
/// `navigator.share` would throw instead of returning a promise.
fn share_link(url: &str) -> Option<js_sys::Promise> {
    let data = web_sys::ShareData::new();
    data.set_title("Oxfer");
    data.set_url(url);
    Some(web_sys::window()?.navigator().share_with_data(&data))
}

/// The link as a QR code, so a phone can open it by scanning the screen. One SVG path of
/// modules; dark on light whatever the theme, because scanners expect that contrast.
#[component]
fn QrLink(url: String) -> Element {
    let Ok(code) = QrCode::encode_text(&url, QrCodeEcc::Medium) else {
        // Longer than a QR code holds; the link and its buttons still work.
        return rsx! {};
    };
    const QUIET_ZONE: i32 = 4;
    let side = code.size() + 2 * QUIET_ZONE;
    let mut modules = String::new();
    for y in 0..code.size() {
        for x in 0..code.size() {
            if code.get_module(x, y) {
                let _ = write!(modules, "M{},{}h1v1h-1z", x + QUIET_ZONE, y + QUIET_ZONE);
            }
        }
    }
    rsx! {
        div { class: "send-qr", role: "img", aria_label: "QR code of the share link",
            svg {
                view_box: "0 0 {side} {side}",
                width: "100%",
                height: "100%",
                rect { width: "{side}", height: "{side}", fill: "white" }
                path { d: modules, fill: "black" }
            }
        }
    }
}

/// Stable row keys for the shared files: the BLAKE3 hash, plus a counter when the same
/// content is shared twice. Index keys would make Dioxus reuse the wrong row once files can
/// be removed one by one.
fn file_keys(files: &[FileMeta]) -> Vec<String> {
    let mut seen: HashMap<String, usize> = HashMap::new();
    files
        .iter()
        .map(|file| {
            let hash = file.hash.to_hex();
            let count = seen.entry(hash.clone()).or_default();
            let key = if *count == 0 {
                hash
            } else {
                format!("{hash}-{count}")
            };
            *count += 1;
            key
        })
        .collect()
}

/// The shared files (hashed, so BLAKE3-checked) and the ones still preparing.
#[component]
fn FilesCard(send: SendSnapshot) -> Element {
    let mut open = use_signal(|| false);
    let total: u64 = send.files.iter().map(|file| file.size).sum();
    let count = send.files.len();
    let summary = match (count, send.preparing.len()) {
        (0, 1) => "Preparing 1 file…".to_string(),
        (0, preparing) => format!("Preparing {preparing} files…"),
        (1, 0) => format!("1 file · {}", format_size(total)),
        (count, 0) => format!("{count} files · {}", format_size(total)),
        (count, preparing) => format!(
            "{count} {} · {} · {preparing} preparing",
            if count == 1 { "file" } else { "files" },
            format_size(total)
        ),
    };
    // On phones the list folds away once the link is ready, so the link stays in view.
    let foldable = matches!(send.link, LinkState::Ready(_)) && count > 0;
    let folded = foldable && !open();
    let keys = file_keys(&send.files);
    rsx! {
        section { class: "card send-files", aria_labelledby: "send-files-title",
            div { class: "send-files-head",
                h2 { id: "send-files-title", {summary} }
                if foldable {
                    button {
                        r#type: "button",
                        class: if folded { "send-files-toggle" } else { "send-files-toggle open" },
                        aria_expanded: if folded { "false" } else { "true" },
                        aria_controls: "send-file-list",
                        aria_label: if folded { "Show files" } else { "Hide files" },
                        onclick: move |_| open.set(!open()),
                        FrameIcon { icon: Icon::ChevronDown }
                    }
                }
                PickButton { class: "outline small send-add",
                    FrameIcon { icon: Icon::Plus }
                    span { "Add files" }
                }
            }
            if count > 0 {
                ul {
                    id: "send-file-list",
                    class: if folded { "send-file-list send-folded" } else { "send-file-list" },
                    aria_label: "Shared files",
                    for (key, file) in keys.iter().zip(send.files.iter()) {
                        li { key: "{key}", class: "send-file",
                            span { class: "send-file-icon", FrameIcon { icon: Icon::File } }
                            div { class: "send-file-text",
                                span { class: "file-name", {file.name.clone()} }
                                span { class: "meta", "{format_size(file.size)} · BLAKE3 ✓" }
                            }
                            // Remove (×): comes in its own PR (stacked on #77) with
                            // `SendIntent::RemoveFile`, by hash. Removing the last file stops
                            // sharing. It goes here, as a labelled "Remove {name}" icon button.
                        }
                    }
                }
            }
            if !send.preparing.is_empty() {
                ul { class: "send-file-list", aria_label: "Files being prepared",
                    for (index, preparing) in send.preparing.iter().enumerate() {
                        li { key: "p{index}", class: "send-file send-preparing",
                            span { class: "send-file-icon", FrameIcon { icon: Icon::File } }
                            div { class: "send-file-text",
                                span { class: "file-name", {preparing.name.clone()} }
                                Progress { fraction: preparing.progress, label: format!("Preparing {}", preparing.name) }
                                span { class: "meta", "Preparing… {percent(preparing.progress)}%" }
                            }
                        }
                    }
                }
            }
        }
    }
}

/// 0.0 ..= 1.0 as a whole percentage.
fn percent(fraction: f32) -> u32 {
    (fraction.clamp(0.0, 1.0) * 100.0).round() as u32
}

/// Everyone downloading from this share.
#[component]
fn Peers(send: SendSnapshot) -> Element {
    rsx! {
        section { class: "card send-peers", aria_labelledby: "peers-title",
            h2 { id: "peers-title", "File activity ({send.peers.len()})" }
            ul { class: "peers",
                for peer in send.peers.iter() {
                    li { key: "{peer.id}", class: "peer",
                        div { class: "title-row",
                            span { class: "mono", {text::short_id(&peer.id).to_string()} }
                            span { {text::phase_text(&peer.progress.phase)} }
                            span { class: "pill", {text::path_badge(&peer.progress.phase, peer.progress.path)} }
                            if let Some(speed) = text::transfer_speed(&peer.progress) {
                                span { class: "meta", {speed} }
                            }
                        }
                        if peer.progress.bytes_total > 0 {
                            Progress {
                                fraction: peer.progress.bytes_done as f32 / peer.progress.bytes_total as f32,
                                label: format!("Transfer to {}", text::short_id(&peer.id)),
                            }
                        }
                        if let Some(error) = &peer.progress.error {
                            ErrorText { text: text::humanize(error) }
                        }
                    }
                }
            }
        }
    }
}
