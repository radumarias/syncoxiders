//! Home (#68): the three ways in (send, receive, chat), the copies kept in this browser, and
//! a drop prompt. One component tree for every width:
//!
//! - phones: each action is a full-width row with an icon and a chevron, and the whole row is
//!   the control (thumb reach); the Copies panel shows only when something is stored.
//! - from 600px: the actions become cards with a visible button, three across once the main
//!   area is wide enough (`@container frame-main`), and the Copies panel sits beside them on
//!   wide screens.
//! - mouse and trackpad devices also get the "Drop files anywhere" prompt; the drop itself is
//!   handled by the frame on the whole page.

use dioxus::prelude::*;
use p2p_transfer::sessions::text::format_size;
use p2p_transfer::sessions::{CopiesIntent, Intent};

use super::{receive::ReceivedList, FrameIcon, Icon, NavLink, PickButton, Pill, Progress};
use crate::core::use_core;
use crate::route::Route;

/// How many files the Copies panel lists before pointing to the Copies screen.
const COPIES_PREVIEW: usize = 4;

#[component]
pub fn Home() -> Element {
    let core = use_core();
    let snap = core.snap();
    let snap = snap.read();
    let sharing = snap.send.sharing;
    let can_pick = snap.can_pick_files;
    rsx! {
        div { class: "home",
            if sharing {
                ActiveShare {}
            }
            div { class: "home-hero",
                Pill { text: "NO ACCOUNT NEEDED" }
                h1 { id: "home-title", "Send files without cloud storage." }
                p { class: "lead", "Pick a file, send them a link, and they save it on their device." }
                p { class: "home-hero-more",
                    "Your file is encrypted while it travels. Oxfer doesn't store a copy on a server or in the cloud."
                }
            }
            div { class: "home-layout",
                div { class: "home-main",
                    ul { class: "home-actions", aria_label: "What do you want to do?",
                        li { class: "card home-action",
                            span { class: "home-action-icon", FrameIcon { icon: Icon::File } }
                            div { class: "home-action-text",
                                h2 { "Send a file" }
                                p { class: "home-action-long", "Pick or drop files. You get a private link." }
                                p { class: "home-action-short", "Get a private link" }
                            }
                            // Opens the picker straight away; the core then switches to Send.
                            PickButton { class: "home-action-go",
                                span { class: "home-action-label", "Choose files" }
                                FrameIcon { icon: Icon::ChevronRight }
                            }
                        }
                        li { class: "card home-action",
                            span { class: "home-action-icon", FrameIcon { icon: Icon::Link } }
                            div { class: "home-action-text",
                                h2 {
                                    "Receive"
                                    span { class: "home-action-long", " on this device" }
                                }
                                p { class: "home-action-long", "Paste the full link someone sent you." }
                                p { class: "home-action-short", "Open or paste a link" }
                            }
                            NavLink { route: Route::Receive, class: "button outline home-action-go",
                                span { class: "home-action-label", "Paste link" }
                                FrameIcon { icon: Icon::ChevronRight }
                            }
                        }
                        li { class: "card home-action",
                            span { class: "home-action-icon", FrameIcon { icon: Icon::Chat } }
                            div { class: "home-action-text",
                                h2 { "Chat room" }
                                p { class: "home-action-long", "Let people and AI agents talk and send files." }
                                p { class: "home-action-short", "People + AI agents" }
                            }
                            button {
                                r#type: "button",
                                class: "button outline home-action-go",
                                onclick: move |_| core.dispatch(Intent::HostChat { for_agents: false }),
                                span { class: "home-action-label", "Open a room" }
                                FrameIcon { icon: Icon::ChevronRight }
                            }
                        }
                    }
                    if can_pick {
                        p { class: "home-drop", "Drop files anywhere to start sharing" }
                    }
                }
                CopiesPanel {}
            }
            // Slot for the install banner. Left empty on purpose: installing is the PWA
            // issue's job (manifest, service worker, `beforeinstallprompt`), not #68's.
            // COULD BE BETTER, with reviewer approval: that issue fills this element in.
            div { id: "home-install", class: "home-install" }
            ReceivedList {}
        }
    }
}

/// How much of `size` is in, for a progress bar.
fn share_of(written: u64, size: u64) -> f32 {
    if size == 0 {
        0.0
    } else {
        written as f32 / size as f32
    }
}

/// One stored file, as the Copies panel lists it.
struct CopyRow {
    id: String,
    index: usize,
    name: String,
    written: u64,
    size: u64,
    verified: bool,
}

/// "Copies on this device": the resumable copies this browser keeps, with Save for finished
/// files. The full list, Continue and Delete stay on the Copies screen.
#[component]
fn CopiesPanel() -> Element {
    let core = use_core();
    let snap = core.snap();
    let snap = snap.read();
    let copies = &snap.copies;
    // Same rule as the Copies screen: no export while the list refreshes or a receive runs.
    let locked = copies.busy || snap.receive.as_ref().is_some_and(|r| r.active());
    let files: Vec<CopyRow> = copies
        .entries
        .iter()
        .flat_map(|entry| {
            entry.files.iter().enumerate().map(|(index, file)| CopyRow {
                id: entry.id.clone(),
                index,
                name: file.name.clone(),
                written: file.written,
                size: file.size,
                verified: file.verified,
            })
        })
        .collect();
    let more = files.len().saturating_sub(COPIES_PREVIEW);
    // Read before the markup: the list below consumes `files`.
    let empty = files.is_empty();
    rsx! {
        section {
            class: if empty { "card home-copies home-copies-empty" } else { "card home-copies" },
            aria_labelledby: "home-copies-title",
            h2 { id: "home-copies-title", "Copies on this device" }
            p { class: "muted small", "Resumable copies kept in this browser." }
            if empty {
                p { class: "muted", "Nothing is saved in this browser." }
            }
            ul { class: "home-copies-list",
                for CopyRow { id, index, name, written, size, verified } in files.into_iter().take(COPIES_PREVIEW) {
                    li { key: "{id}-{index}", class: "home-copy",
                        span { class: "home-copy-icon", FrameIcon { icon: Icon::File } }
                        div { class: "home-copy-text",
                            span { class: "file-name", {name.clone()} }
                            if verified {
                                span { class: "meta home-copy-ok", "✓ verified · {format_size(size)}" }
                            } else {
                                Progress {
                                    fraction: share_of(written, size),
                                    label: format!("{name} saved so far"),
                                }
                                span { class: "meta", "{format_size(written)} / {format_size(size)} · unfinished" }
                            }
                        }
                        if verified {
                            // COULD BE BETTER, with reviewer approval: this Save repeats the
                            // Copies screen's "Download file"; a shared button in copies.rs
                            // would keep the two in step.
                            button {
                                r#type: "button",
                                class: "button outline small",
                                disabled: locked,
                                aria_label: "Save {name}",
                                onclick: {
                                    let id = id.clone();
                                    move |_| core.dispatch(Intent::Copies(CopiesIntent::Export(id.clone(), index)))
                                },
                                "Save"
                            }
                        }
                    }
                }
            }
            if more > 0 {
                p { class: "muted small", "And {more} more." }
            }
            NavLink { route: Route::Copies, class: "home-copies-link", "Open Copies" }
        }
    }
}

/// Sharing goes on while the user looks elsewhere; say so and offer the way back.
#[component]
pub fn ActiveShare() -> Element {
    rsx! {
        section { class: "card notice", aria_labelledby: "active-share",
            h2 { id: "active-share", "Your files are still available" }
            p { "People with your link can still download them." }
            NavLink { route: Route::Send, class: "button outline", "Back to sharing" }
        }
    }
}
