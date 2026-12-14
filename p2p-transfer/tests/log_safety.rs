//! Share links and capabilities never reach the user-visible log.
//!
//! "Copy logs" (and the egui Terminal Output) export `logging`'s ring buffer, so a bearer
//! link or access code logged anywhere in the engine would leak with it. This runs a real
//! share, download and chat room through the session core over loopback, with the app's
//! own logger, and scans every buffered line.
//!
//! It is an integration test on purpose: the logger is process-wide, and unit tests install
//! `env_logger` in their binary, which would keep the app's logger (and the buffer) out.
#![cfg(not(target_arch = "wasm32"))]

use std::sync::Arc;
use std::time::Duration;

use p2p_transfer::file_io::{AnySink, MemSink};
use p2p_transfer::logging::terminal_lines_after;
use p2p_transfer::node::RelayChoice;
use p2p_transfer::sessions::{
    ChatIntent, Config, Intent, LinkState, Oxfer, PickedFile, ReceiveIntent, SaveTarget, Snapshot,
    TestPlatform,
};

fn offline() -> Oxfer {
    Oxfer::new(Config {
        relay: RelayChoice::None,
        platform: Arc::new(TestPlatform::default()),
        manage_history: false,
    })
}

/// Tick until `done` returns a value, like a UI frame loop.
async fn until<T>(oxfer: &mut Oxfer, mut done: impl FnMut(&Snapshot) -> Option<T>) -> T {
    let mut changes = oxfer.notifier().subscribe();
    loop {
        oxfer.tick();
        if let Some(value) = done(&oxfer.snapshot()) {
            return value;
        }
        let _ = tokio::time::timeout(Duration::from_millis(20), changes.changed()).await;
    }
}

/// The secret parts of a link: the whole link, its ticket and its access code.
fn secrets(link: &str) -> Vec<String> {
    let fragment = link.split_once('#').expect("a link has a fragment").1;
    let cap = fragment
        .split('&')
        .find_map(|token| token.strip_prefix("cap="))
        .expect("a link has an access code");
    let ticket = fragment
        .split('&')
        .find(|token| token.starts_with("endpoint"))
        .expect("a link has a ticket");
    vec![link.to_string(), ticket.to_string(), cap.to_string()]
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn local_test_links_and_capabilities_never_reach_the_log() {
    p2p_transfer::init_logging();
    let start = p2p_transfer::logging::terminal_generation();

    let mut sender = offline();
    let mut receiver = offline();
    let mut host = offline();
    let mut guest = offline();
    let data = bytes::Bytes::from(vec![42u8; 200_000]);

    let links = tokio::time::timeout(Duration::from_secs(60), async {
        // A share, downloaded in full.
        sender
            .picks()
            .push(PickedFile::from_bytes("report.pdf", data.clone()));
        let share = until(&mut sender, |s| match &s.send.link {
            LinkState::Ready(link) => Some(link.as_str().to_string()),
            _ => None,
        })
        .await;
        receiver.dispatch(Intent::OpenLink(share.clone()));
        let manifest = until(&mut receiver, |s| {
            s.receive
                .as_ref()
                .and_then(|r| r.manifest())
                .map(<[_]>::to_vec)
        })
        .await;
        let sink = AnySink::Mem(MemSink::new(manifest[0].name.clone(), data.len()));
        receiver.dispatch(Intent::Receive(ReceiveIntent::Save(SaveTarget::Sinks(
            vec![sink],
        ))));
        until(&mut receiver, |s| {
            if let Some(error) = s.receive.as_ref().and_then(|r| r.error.clone()) {
                panic!("receive failed: {error}");
            }
            (!s.received.is_empty()).then_some(())
        })
        .await;

        // A room, where the guest posts the share link the way people do.
        host.dispatch(Intent::HostChat { for_agents: true });
        let room = until(&mut host, |s| {
            s.chat
                .as_ref()
                .and_then(|c| c.links.as_ref())
                .map(|l| (l.link.as_str().to_string(), l.agent.as_str().to_string()))
        })
        .await;
        guest.dispatch(Intent::OpenLink(room.0.clone()));
        until(&mut guest, |s| {
            s.chat.as_ref().is_some_and(|c| c.open()).then_some(())
        })
        .await;
        guest.dispatch(Intent::Chat(ChatIntent::Say(format!(
            "here it is: {share}"
        ))));
        until(&mut host, |s| {
            s.chat
                .as_ref()
                .is_some_and(|c| c.lines.iter().any(|l| l.text.contains(&share)))
                .then_some(())
        })
        .await;
        guest.dispatch(Intent::GoHome);
        host.dispatch(Intent::GoHome);
        vec![share, room.0, room.1]
    })
    .await
    .expect("share, download and chat finished in time");

    let (_, logged) = terminal_lines_after(start);
    let logged: Vec<String> = logged.into_iter().map(|(_, line)| line).collect();
    // Guard against a silent pass: the buffer really captured this run.
    assert!(
        logged.iter().any(|l| l.contains("ready to share"))
            && logged.iter().any(|l| l.contains("chat: room open")),
        "the app's logger did not capture this run: {logged:#?}"
    );
    for link in &links {
        for secret in secrets(link) {
            let leaked: Vec<_> = logged.iter().filter(|l| l.contains(&secret)).collect();
            assert!(
                leaked.is_empty(),
                "a link secret reached the log: {leaked:#?}"
            );
        }
    }
}
