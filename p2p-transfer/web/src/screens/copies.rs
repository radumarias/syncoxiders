//! Copies (#68): the resumable copies this browser keeps in its private storage (OPFS). One
//! component tree for every width: each saved transfer is a card with its totals and files,
//! and cards sit two across once the main area is wide enough (`@container frame-main`). On
//! phones every action is a full-width button.
//!
//! Finished files are handed to the browser with Download; unfinished transfers continue
//! with Continue download, which opens a receive that resumes from the saved copy. Delete
//! asks first.

use dioxus::prelude::*;
use p2p_transfer::sessions::text::format_size;
use p2p_transfer::sessions::{CopiesIntent, Intent};

use super::{ErrorText, FrameIcon, Icon, NavLink, Progress};
use crate::core::use_core;
use crate::route::{use_router, Route};

/// Copies kept in this browser's private storage (OPFS) for resumable downloads.
#[component]
pub fn Copies() -> Element {
    let core = use_core();
    let snap = core.snap();
    let snap = snap.read();
    let copies = &snap.copies;
    let receiving = snap.receive.as_ref().is_some_and(|r| r.active());
    // No export, resume or delete while the list refreshes or a receive is writing.
    let locked = copies.busy || receiving;
    let mut confirm = use_signal(|| None::<String>);

    rsx! {
        div { class: "copies-page", aria_busy: copies.busy,
            div { class: "title-row copies-head",
                h1 { id: "copies-title", "Saved files in this browser" }
                button {
                    r#type: "button",
                    class: "button outline small",
                    disabled: copies.busy,
                    onclick: move |_| core.dispatch(Intent::Copies(CopiesIntent::Refresh)),
                    "Refresh"
                }
            }
            p { class: "muted copies-intro",
                "To continue an unfinished download, open the sender's link again. If they closed the app, ask for a new link to the same files. These copies stay in this browser, not on a server. They may disappear if browser data is cleared or space runs low. Links aren't saved here."
            }
            if receiving && !copies.entries.is_empty() {
                p { class: "muted small copies-locked", role: "status",
                    "A file is being received. These copies unlock when it finishes or is cancelled."
                }
            }
            if copies.busy && copies.entries.is_empty() {
                p { class: "busy", role: "status", "Checking saved files…" }
            }
            if copies.entries.is_empty() && !copies.busy {
                div { class: "card copies-empty",
                    p { "Nothing is saved in this browser." }
                    NavLink { route: Route::Receive, class: "button outline", "Receive a file" }
                }
            }
            ul { class: "copies copies-list", aria_labelledby: "copies-title",
                for (number, entry) in copies.entries.iter().enumerate() {
                    CopyCard {
                        key: "{entry.id}",
                        number,
                        id: entry.id.clone(),
                        files: entry
                            .files
                            .iter()
                            .map(|file| StoredRow {
                                name: file.name.clone(),
                                size: file.size,
                                written: file.written,
                                verified: file.verified,
                            })
                            .collect::<Vec<_>>(),
                        locked,
                        confirming: confirm().as_deref() == Some(entry.id.as_str()),
                        on_confirm: move |id: Option<String>| confirm.set(id),
                    }
                }
            }
            if let Some(error) = &copies.error {
                ErrorText { text: error.clone() }
            }
        }
    }
}

/// One stored file, as a card shows it.
#[derive(Clone, PartialEq)]
struct StoredRow {
    name: String,
    size: u64,
    written: u64,
    verified: bool,
}

/// How much of `size` is in, for a progress bar.
fn share_of(written: u64, size: u64) -> f32 {
    if size == 0 {
        0.0
    } else {
        written as f32 / size as f32
    }
}

/// One saved transfer: its totals, its files, and what can be done with it.
#[component]
fn CopyCard(
    number: usize,
    id: String,
    files: Vec<StoredRow>,
    locked: bool,
    confirming: bool,
    on_confirm: EventHandler<Option<String>>,
) -> Element {
    let core = use_core();
    let router = use_router();
    let size: u64 = files.iter().map(|file| file.size).sum();
    let written: u64 = files.iter().map(|file| file.written.min(file.size)).sum();
    let finished = files.iter().all(|file| file.verified);
    let title = match files.as_slice() {
        [only] => only.name.clone(),
        _ => format!("{} files", files.len()),
    };
    let title_id = format!("copies-entry-{number}");
    rsx! {
        li { class: "card copies-entry", aria_labelledby: title_id.clone(),
            div { class: "copies-entry-head",
                h2 { id: title_id.clone(), class: "copies-entry-title", {title} }
                if finished {
                    span { class: "pill ok", "Ready to save" }
                } else {
                    span { class: "pill copies-unfinished", "Unfinished" }
                }
            }
            p { class: "meta copies-entry-total",
                if finished {
                    "{format_size(size)} · every file checked"
                } else {
                    "{format_size(written)} of {format_size(size)} saved"
                }
            }
            if !finished {
                Progress { fraction: share_of(written, size), label: "Saved so far" }
            }
            ul { class: "copies-files", aria_label: "Files in this copy",
                for (index, file) in files.iter().enumerate() {
                    li { key: "{index}", class: "copies-file",
                        span { class: "copies-file-icon", FrameIcon { icon: Icon::File } }
                        div { class: "copies-file-text",
                            span { class: "file-name", {file.name.clone()} }
                            if file.verified {
                                span { class: "meta copies-file-ok", "✓ verified · {format_size(file.size)}" }
                            } else {
                                Progress {
                                    fraction: share_of(file.written, file.size),
                                    label: format!("{} saved so far", file.name),
                                }
                                span { class: "meta", "{format_size(file.written)} / {format_size(file.size)}" }
                            }
                        }
                        if file.verified {
                            button {
                                r#type: "button",
                                class: "button outline small copies-download",
                                disabled: locked,
                                aria_label: "Download {file.name}",
                                // Inside the click: the browser's download needs the gesture.
                                onclick: {
                                    let id = id.clone();
                                    move |_| core.dispatch(Intent::Copies(CopiesIntent::Export(id.clone(), index)))
                                },
                                "Download file"
                            }
                        }
                    }
                }
            }
            div { class: "copies-actions",
                if confirming {
                    p { class: "copies-confirm", role: "alert", "Delete this copy and its saved progress?" }
                    button {
                        r#type: "button",
                        class: "button outline danger",
                        disabled: locked,
                        onclick: {
                            let id = id.clone();
                            move |_| {
                                core.dispatch(Intent::Copies(CopiesIntent::Discard(id.clone())));
                                on_confirm.call(None);
                            }
                        },
                        "Delete permanently"
                    }
                    button {
                        r#type: "button",
                        class: "button outline",
                        // The safe answer takes focus, so the question is not lost for
                        // keyboard and screen reader users when Delete disappears.
                        onmounted: move |event: MountedEvent| async move {
                            let _ = event.data().set_focus(true).await;
                        },
                        onclick: move |_| on_confirm.call(None),
                        "Keep"
                    }
                } else {
                    if !finished {
                        button {
                            r#type: "button",
                            class: "button primary",
                            disabled: locked,
                            onclick: {
                                let id = id.clone();
                                move |_| {
                                    core.dispatch(Intent::ResumeLocalCopy(id.clone()));
                                    // The core is now receiving, but the router lets Copies
                                    // show over any activity, so it would stay here. Go to
                                    // Receive, where the sender's link is pasted.
                                    // COULD BE BETTER, with reviewer approval: route.rs
                                    // follows the core off Copies when an action on Copies
                                    // starts a receive.
                                    router.go(Route::Receive);
                                }
                            },
                            "Continue download"
                        }
                    }
                    button {
                        r#type: "button",
                        class: "button outline",
                        disabled: locked,
                        onclick: {
                            let id = id.clone();
                            move |_| on_confirm.call(Some(id.clone()))
                        },
                        "Delete saved copy"
                    }
                }
            }
        }
    }
}
