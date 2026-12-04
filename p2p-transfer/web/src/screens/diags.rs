//! Network diagnostics (`/diags`, see `docs/diagnostics.md`): local relay checks, the paired
//! peer test, and a report to copy. The checks themselves run in the session core.

use dioxus::prelude::*;
use p2p_transfer::i18n::Msg;
use p2p_transfer::sessions::{DiagnosticsIntent, Intent};

use super::{home::ActiveShare, logs::use_log_panel, CopyButton};
use crate::core::use_core;

#[component]
pub fn Diags() -> Element {
    let core = use_core();
    let logs = use_log_panel();
    let snap = core.snap();
    let snap = snap.read();
    let Some(diag) = snap.diagnostics.clone() else {
        return rsx! {};
    };
    let run = move |intent| move |_| core.dispatch(Intent::Diagnostics(intent));

    rsx! {
        if snap.send.sharing {
            ActiveShare {}
        }
        section { class: "card", aria_labelledby: "diag-title", aria_busy: diag.running || diag.busy,
            h1 { id: "diag-title", {Msg::NetworkDiagnostics.text()} }
            p { {Msg::DiagCompareReports.text()} }

            h2 { "Peer test" }
            if let Some(session) = &diag.session {
                p { class: "mono", {Msg::DiagSessionId.with(&[("session", &session)])} }
            }
            if diag.has_target || (diag.peer_link.is_none() && diag.completed.is_none()) {
                button {
                    r#type: "button",
                    class: "button primary",
                    disabled: diag.busy,
                    onclick: run(DiagnosticsIntent::StartPeerTest),
                    if diag.has_target { {Msg::TestPeerConnection.text()} } else { {Msg::StartPeerTest.text()} }
                }
            }
            if let Some(peer_link) = &diag.peer_link {
                p { {Msg::DiagPeerTestInstructions.text()} }
                p { class: "mono wrap", {peer_link.clone()} }
                div { class: "actions",
                    CopyButton { text: peer_link.clone(), label: Msg::CopyPeerTestLink.text(), class: "outline" }
                    button { r#type: "button", class: "button outline", onclick: run(DiagnosticsIntent::StopPeerTest), {Msg::StopPeerTest.text()} }
                }
            }
            if diag.busy {
                p { role: "status", class: "busy", {Msg::DiagPeerStarting.text()} }
            }
            if let Some(outcome) = &diag.outcome {
                p { role: "status", {outcome.clone()} }
            }
            if let Some(completed) = diag.completed {
                p { {Msg::DiagIncomingPings.with(&[("completed", &completed)])} }
            }

            h2 { "Local checks" }
            p { {Msg::DiagLocalLinkNote.text()} }
            p { class: "mono wrap", {diag.local_link.clone()} }
            CopyButton { text: diag.local_link.clone(), label: Msg::CopyLocalChecksLink.text(), class: "outline" }
            if diag.running {
                p { role: "status", class: "busy", {Msg::DiagRelayTesting.text()} }
                // The core reports no fraction, so the bar is indeterminate.
                progress { class: "progress", aria_label: "Running local checks" }
            } else {
                div { class: "actions",
                    button { r#type: "button", class: "button outline", onclick: run(DiagnosticsIntent::RunChecks), {Msg::RunChecksAgain.text()} }
                }
            }

            if let Some(full) = diag.full_report() {
                h2 { "Report" }
                p { {Msg::DiagReportReview.text()} }
                div { class: "actions",
                    CopyButton { text: full.clone(), label: "Copy report", class: "primary" }
                    button {
                        r#type: "button",
                        class: "button outline",
                        onclick: move |_| logs.show(),
                        "Show logs"
                    }
                }
                details { class: "technical",
                    summary { "Technical details" }
                    pre { class: "report", {full} }
                    p { class: "meta", {Msg::BuildLabel.with(&[("label", &p2p_transfer::BUILD_LABEL)])} }
                    p { class: "meta", {Msg::BuildCommitTime.with(&[("time", &p2p_transfer::BUILD_COMMITTED_AT)])} }
                }
            }
        }
    }
}
