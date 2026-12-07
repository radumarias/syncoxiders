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

use dioxus::prelude::*;
use p2p_transfer::sessions::text::{self, format_size, LINK_WARNING};
use p2p_transfer::sessions::{Intent, LinkState, SendIntent, SendSnapshot, WakeLock};
use wasm_bindgen::{JsCast as _, JsValue};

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
            rsx! {
                p { class: "muted", "Send this link to the person you chose." }
                // QR code: needs a QR crate in web/Cargo.toml, which waits for the
                // maintainer (question 2 in the PR). It would render here, above the link.
                label { r#for: "share-link", class: "visually-hidden", "Share link" }
                input { id: "share-link", class: "mono send-link-input", readonly: true, value: url.clone() }
                div { class: "send-link-actions",
                    if shareable {
                        ShareButton { url: url.clone() }
                        CopyButton { text: url.clone(), class: "outline" }
                    } else {
                        CopyButton { text: url.clone(), class: "primary" }
                    }
                    // "Copy for agent": the core has an agent prompt only for chat links
                    // (question 3 in the PR). With approval, a send-link prompt in
                    // sessions::text would be copied by a second CopyButton here.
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
                li { span { class: "pill send-pill ok", "Waiting for receiver" } }
            }
            li { span { class: "pill send-pill {wake_tone}", {wake} } }
        }
    }
}

/// Native share sheet (phones, some desktops). Shown only where the browser has one; Copy
/// link stays next to it either way.
#[component]
fn ShareButton(url: String) -> Element {
    let core = use_core();
    rsx! {
        button {
            r#type: "button",
            class: "button primary send-share",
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

/// Open the share sheet for `url`. `navigator.share` is read by name: it saves enabling
/// the ShareData web-sys feature in web/Cargo.toml.
/// COULD BE BETTER, with reviewer approval: enable `ShareData` and call
/// `Navigator::share_with_data` instead.
fn share_link(url: &str) -> Option<js_sys::Promise> {
    let navigator = web_sys::window()?.navigator();
    let share = js_sys::Reflect::get(&navigator, &JsValue::from_str("share"))
        .ok()?
        .dyn_into::<js_sys::Function>()
        .ok()?;
    let data = js_sys::Object::new();
    js_sys::Reflect::set(
        &data,
        &JsValue::from_str("title"),
        &JsValue::from_str("Oxfer"),
    )
    .ok()?;
    js_sys::Reflect::set(&data, &JsValue::from_str("url"), &JsValue::from_str(url)).ok()?;
    share
        .call1(&navigator, &data)
        .ok()?
        .dyn_into::<js_sys::Promise>()
        .ok()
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
                    for (index, file) in send.files.iter().enumerate() {
                        li { key: "{index}", class: "send-file",
                            span { class: "send-file-icon", FrameIcon { icon: Icon::File } }
                            div { class: "send-file-text",
                                span { class: "file-name", {file.name.clone()} }
                                span { class: "meta", "{format_size(file.size)} · BLAKE3 ✓" }
                            }
                            // Remove (×): needs a per-file remove intent in the session core
                            // (question 1 in the PR). With approval it would go here, as a
                            // labelled "Remove {name}" icon button.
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
