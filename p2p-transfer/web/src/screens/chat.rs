//! The chat room: host and guest views, the agent prompt card, the transcript and the
//! composer. The room itself (roster, transcript, the `oxfer:chat` page-script bridge and
//! leaving on `pagehide`) lives in the session core and `assets/chat-bridge.js`; this
//! screen only renders the snapshot.

use dioxus::prelude::*;
use p2p_transfer::i18n::Msg;
use p2p_transfer::sessions::chat::{agent_prompt, shared_file_links};
use p2p_transfer::sessions::{ChatIntent, ChatLine, ChatRole, ChatSnapshot, ChatStatus, Intent};
use p2p_transfer::theme::{member_slot, Theme};

use super::{
    coarse_pointer, focus_element, near_bottom, scroll_to_bottom, CopyButton, ErrorText, Pill,
};
use crate::appearance::use_appearance;
use crate::core::use_core;

const MESSAGES_ID: &str = "chat-messages";
const INPUT_ID: &str = "chat-input";

#[component]
pub fn Chat() -> Element {
    let core = use_core();
    let snap = core.snap();
    let mut draft = use_signal(String::new);
    // Follow new messages only while the reader is at the bottom; scrolling up to reread
    // stops it until they come back down. Not a signal: scrolling must not re-render.
    let mut pinned = use_hook(|| CopyValue::new(true));
    let theme = *use_appearance().theme.read();

    let chat = snap.read().chat.clone();
    let room = chat.as_ref().map(|chat| chat.id);
    let open = chat.as_ref().is_some_and(ChatSnapshot::open);
    let count = chat.as_ref().map_or(0, |chat| chat.lines.len());
    let last = chat.as_ref().and_then(|chat| chat.lines.last().cloned());

    // A different room starts with an empty draft, scrolled to the end, and (on desktop)
    // the cursor in the composer, as the egui app does. Phones skip the focus: it would
    // open the keyboard over the room link the host is about to copy.
    use_effect(use_reactive!(|room, open| {
        let _ = room;
        draft.set(String::new());
        pinned.set(true);
        if open && !coarse_pointer() {
            focus_element(INPUT_ID);
        }
    }));
    // The transcript is capped, so at the cap the count stays put while the last line
    // changes: follow both.
    use_effect(use_reactive!(|count, last| {
        let _ = (count, last);
        if *pinned.peek() {
            scroll_to_bottom(MESSAGES_ID);
        }
    }));

    let Some(chat) = chat else {
        return rsx! { StartRoom {} };
    };
    let host = chat.role == ChatRole::Host;
    let origin = web_sys::window()
        .and_then(|w| w.location().origin().ok())
        .unwrap_or_default();

    rsx! {
        section { class: "card chat", aria_labelledby: "chat-title",
            div { class: "title-row",
                h1 { id: "chat-title", "Chat room" }
                Pill { text: "ENCRYPTED" }
            }
            match &chat.status {
                ChatStatus::Starting => rsx! {
                    p { role: "status", class: "busy", if host { {Msg::ChatOpeningRoom.text()} } else { {Msg::ChatConnectingRoom.text()} } }
                },
                ChatStatus::Open => rsx! {
                    p { class: "muted", if host { {Msg::ChatKeepOpenRoomCloses.text()} } else { {Msg::ChatKeepOpenTalking.text()} } }
                },
                ChatStatus::Failed(message) => rsx! { ErrorText { text: message.clone() } },
                ChatStatus::Closed => rsx! { p { class: "muted", {Msg::ChatRoomClosed.text()} } },
            }
            if let Some(links) = &chat.links {
                div { class: "link-box",
                    label { r#for: "room-link", {Msg::ChatLinkHintTalk.text()} }
                    input { id: "room-link", class: "mono", readonly: true, value: links.link.as_str() }
                    div { class: "actions",
                        CopyButton { text: links.link.as_str().to_string(), class: "primary" }
                    }
                    p { class: "warn", {Msg::ChatLinkTrustWarning.text()} }
                }
                AgentPrompt { prompt: agent_prompt(links.agent.as_str()), for_agents: chat.for_agents }
            }
            if !chat.members.is_empty() {
                h2 { "In the room" }
                ul { class: "members",
                    for member in chat.members.iter() {
                        li {
                            key: "{member}",
                            class: "pill member",
                            "data-member": member_slot(theme, member),
                            "data-you": (chat.you.as_deref() == Some(member.as_str())).then_some("true"),
                            if chat.you.as_deref() == Some(member.as_str()) { "{member} (you)" } else { {member.clone()} }
                        }
                    }
                }
            }
            ol {
                id: MESSAGES_ID,
                class: "messages",
                aria_live: "polite",
                aria_label: "Messages",
                tabindex: "0",
                onscroll: move |_| {
                    let at_end = near_bottom(MESSAGES_ID);
                    if *pinned.peek() != at_end {
                        pinned.set(at_end);
                    }
                },
                if chat.lines.is_empty() {
                    li { class: "muted", {Msg::ChatNoMessages.text()} }
                }
                for line in chat.lines.iter() {
                    Line { key: "{line.seq}", line: line.clone(), you: chat.you.clone(), theme, origin: origin.clone() }
                }
            }
            if chat.open() {
                form {
                    class: "composer",
                    onsubmit: move |event| {
                        event.prevent_default();
                        let text = draft.peek().trim().to_string();
                        if !text.is_empty() {
                            core.dispatch(Intent::Chat(ChatIntent::Say(text)));
                            draft.set(String::new());
                            // Your own message always scrolls into view.
                            pinned.set(true);
                        }
                        // Clicking Send moved focus to the button; Enter left it on the
                        // input. Either way the next message starts in the input, and a
                        // phone keyboard stays up.
                        focus_element(INPUT_ID);
                    },
                    label { r#for: INPUT_ID, class: "visually-hidden", "Message" }
                    input {
                        id: INPUT_ID,
                        autocomplete: "off",
                        enterkeyhint: "send",
                        placeholder: Msg::ChatInputHint.text(),
                        value: draft,
                        oninput: move |event| draft.set(event.value()),
                    }
                    button { r#type: "submit", class: "button primary", "Send" }
                }
            }
            button {
                r#type: "button",
                class: "button outline",
                onclick: move |_| core.dispatch(Intent::GoHome),
                {chat.leave_label()}
            }
        }
    }
}

/// One transcript line: a notice, or a message with its sender in their member colour and
/// any Oxfer file links in it shown as attachments.
#[component]
fn Line(line: ChatLine, you: Option<String>, theme: Theme, origin: String) -> Element {
    let Some(from) = &line.from else {
        return rsx! { li { class: "notice", {line.text.clone()} } };
    };
    let mine = you.as_deref() == Some(from.as_str());
    let files = shared_file_links(&line.text, &origin);
    rsx! {
        li { class: "message",
            strong {
                class: "from",
                "data-member": member_slot(theme, from),
                "data-you": mine.then_some("true"),
                "{from} "
            }
            span { class: "text", {line.text.clone()} }
            for (index, link) in files.into_iter().enumerate() {
                // A new tab, so opening the file does not leave the room.
                a {
                    key: "{index}",
                    class: "attachment",
                    href: link,
                    target: "_blank",
                    rel: "noopener noreferrer",
                    // A bearer link another member posted: say whose it is, next to
                    // the warning, so nobody opens a stranger's file by mistake.
                    aria_label: if mine { "Files you shared. Opens in a new tab.".to_string() } else { format!("Files shared by {from}. Opens in a new tab. Open files only from people you trust.") },
                    span { class: "attachment-icon", aria_hidden: "true", "↓" }
                    span { class: "attachment-text",
                        if mine {
                            strong { "Files you shared" }
                        } else {
                            strong {
                                "Files from "
                                span {
                                    class: "from",
                                    "data-member": member_slot(theme, from),
                                    {from.clone()}
                                }
                            }
                            span { class: "warn small", "Open files only from people you trust." }
                        }
                        span { class: "muted small", "Opens in a new tab" }
                    }
                }
            }
        }
    }
}

/// The agent brief as a prompt card: what it is, one copy button, and the full text folded
/// away until someone wants to read it.
#[component]
fn AgentPrompt(prompt: String, for_agents: bool) -> Element {
    rsx! {
        section { class: "agent-prompt", aria_labelledby: "agent-prompt-title",
            h2 { id: "agent-prompt-title",
                span { class: "agent-prompt-icon mono", aria_hidden: "true", ">_" }
                {Msg::AgentPromptTitle.text()}
            }
            p { class: "muted small", {Msg::AgentPromptBody.text()} }
            div { class: "actions",
                CopyButton {
                    text: prompt.clone(),
                    label: "Copy prompt",
                    class: if for_agents { "primary" } else { "outline" },
                }
            }
            details { class: "prompt-text",
                summary { "Show the full prompt" }
                pre { class: "report", {prompt} }
            }
        }
    }
}

#[component]
fn StartRoom() -> Element {
    let core = use_core();
    rsx! {
        section { class: "card", aria_labelledby: "chat-start",
            h1 { id: "chat-start", "Chat room" }
            p { "Open an encrypted room and send its link to the person you want to talk to. Nothing is stored; the room closes when you leave." }
            div { class: "actions",
                button {
                    r#type: "button",
                    class: "button primary",
                    onclick: move |_| core.dispatch(Intent::HostChat { for_agents: false }),
                    {Msg::StartAChatRoom.text()}
                }
                button {
                    r#type: "button",
                    class: "button outline",
                    onclick: move |_| core.dispatch(Intent::HostChat { for_agents: true }),
                    {Msg::StartARoomForAgents.text()}
                }
            }
            p { class: "muted", "Got a room link? Open it in this browser to join." }
        }
    }
}
