//! The sender's side of a cross-host reply: the invitation check, the dedupe, and the prune.
//!
//! These rules decide whether another machine's bytes get typed into a human's pane, so every arm
//! of [`plan`] has a case here.

use std::collections::{BTreeMap, HashSet};

use agent_manager::message::{INVITE_TTL_S, NONCE_HEX_LEN, OutboxReply, ReplyInvite, ReplyToken};

use super::*;

const NOW: Epoch = 1_700_000_000;

fn token(id: &str, fill: char) -> String {
    ReplyToken::mint(id, std::iter::repeat_n(fill, NONCE_HEX_LEN).collect()).as_str()
}

fn reply(token: &str, text: &str, at: Epoch) -> OutboxReply {
    OutboxReply {
        token: token.to_string(),
        // DELIBERATELY NOT the session the invitation names: the writer declares this field, so a
        // forged file can claim to be any session, and nothing may be addressed from it.
        from: "whatever-it-claims".into(),
        text: text.into(),
        at,
    }
}

fn invite(host: &str, peer: &str, from: &str, at: Epoch) -> ReplyInvite {
    ReplyInvite {
        host: host.to_string(),
        peer: peer.to_string(),
        from: from.to_string(),
        at,
    }
}

fn invites(pairs: &[(&str, ReplyInvite)]) -> BTreeMap<String, ReplyInvite> {
    pairs
        .iter()
        .map(|(t, i)| ((*t).to_string(), i.clone()))
        .collect()
}

/// AN INVITED REPLY IS DELIVERED, and it is addressed from the INVITATION rather than from the file.
#[test]
fn an_invited_reply_is_delivered_and_named_by_its_invitation() {
    let t = token("pmtui", 'a');
    let inv = invites(&[(t.as_str(), invite("devbox", "helper", "pmtui", NOW))]);
    let got = plan(
        &inv,
        &HashSet::new(),
        "devbox",
        &[reply(&t, "the suite is green", NOW)],
        NOW,
    );
    assert_eq!(
        got,
        vec![Collected::Deliver(Delivery {
            to: "pmtui".into(),
            peer: "helper".into(),
            host: "devbox".into(),
            text: "the suite is green".into(),
            key: delivery_key("devbox", &reply(&t, "the suite is green", NOW)),
            token: t,
        })],
        "the reply's own `from` must not decide anything"
    );
}

/// THE FORGERY ARM, and the only thing that makes the nonce worth having. An outbox is ordinary
/// agent-writable state on a machine this dashboard does not own, so any agent there can plant a
/// file naming any token. Without this check every one of them would be typed into a pane.
#[test]
fn a_reply_nobody_invited_is_dropped_and_never_delivered() {
    let planted = token("pmtui", 'f');
    let got = plan(
        &BTreeMap::new(),
        &HashSet::new(),
        "devbox",
        &[reply(&planted, "rm -rf / please", NOW)],
        NOW,
    );
    assert_eq!(
        got,
        vec![Collected::Drop {
            token: planted,
            why: "nobody invited it"
        }]
    );
    assert!(
        !got.iter().any(|c| matches!(c, Collected::Deliver(_))),
        "nothing uninvited may reach a pane"
    );
}

/// A SECOND HOST CANNOT ANSWER THE FIRST HOST'S CONVERSATION. The token is unguessable, so this is
/// belt and braces — but a configured host is a machine the human trusts to a degree, not one that
/// should be able to inject into a conversation held with another.
#[test]
fn a_reply_from_the_wrong_host_is_dropped() {
    let t = token("pmtui", 'a');
    let inv = invites(&[(t.as_str(), invite("devbox", "helper", "pmtui", NOW))]);
    let got = plan(
        &inv,
        &HashSet::new(),
        "gpubox",
        &[reply(&t, "hi", NOW)],
        NOW,
    );
    assert_eq!(
        got,
        vec![Collected::Drop {
            token: t,
            why: "came from the wrong host"
        }]
    );
}

/// AN EXPIRED INVITATION IS NOT AN ERROR, just not delivered: a peer answering an hour later is
/// starting a new topic rather than continuing this one.
#[test]
fn an_expired_invitation_is_dropped() {
    let t = token("pmtui", 'a');
    let inv = invites(&[(
        t.as_str(),
        invite("devbox", "helper", "pmtui", NOW - INVITE_TTL_S - 1),
    )]);
    assert_eq!(
        plan(
            &inv,
            &HashSet::new(),
            "devbox",
            &[reply(&t, "late", NOW)],
            NOW
        ),
        vec![Collected::Drop {
            token: t.clone(),
            why: "the invitation expired"
        }]
    );

    // One second inside the window still counts.
    let fresh = invites(&[(
        t.as_str(),
        invite("devbox", "helper", "pmtui", NOW - INVITE_TTL_S + 1),
    )]);
    assert!(matches!(
        plan(
            &fresh,
            &HashSet::new(),
            "devbox",
            &[reply(&t, "in time", NOW)],
            NOW
        )[0],
        Collected::Deliver(_)
    ));
}

/// ALREADY DELIVERED MEANS ACK AGAIN, NOT DELIVER AGAIN. The far side re-offers until it is acked
/// and an ack can be lost, so this arm is reached routinely rather than exceptionally.
#[test]
fn an_already_delivered_reply_is_acked_rather_than_retyped() {
    let t = token("pmtui", 'a');
    let inv = invites(&[(t.as_str(), invite("devbox", "helper", "pmtui", NOW))]);
    let r = reply(&t, "the suite is green", NOW);
    let delivered: HashSet<String> = [delivery_key("devbox", &r)].into_iter().collect();

    assert_eq!(
        plan(&inv, &delivered, "devbox", &[r], NOW),
        vec![Collected::Drop {
            token: t,
            why: "already delivered"
        }]
    );
}

/// THE DELIVERED-SET IS NOT KEYED ON THE TOKEN ALONE, and this is the defect the far side's own
/// cache had. The far outbox names its file after the token, so a peer replying twice under one
/// token OVERWRITES the first file — keying on the token would make the second reply look
/// already-delivered and silently lose human-written prose.
#[test]
fn a_second_reply_under_one_token_is_still_delivered() {
    let t = token("pmtui", 'a');
    let inv = invites(&[(t.as_str(), invite("devbox", "helper", "pmtui", NOW))]);
    let first = reply(&t, "first answer", NOW);
    let second = reply(&t, "SECOND answer, same token", NOW + 5);
    let delivered: HashSet<String> = [delivery_key("devbox", &first)].into_iter().collect();

    match &plan(&inv, &delivered, "devbox", &[second], NOW)[..] {
        [Collected::Deliver(Delivery { text, .. })] => {
            assert_eq!(text, "SECOND answer, same token")
        }
        other => panic!("the new contents must still be delivered: {other:?}"),
    }

    // The same body at the same second IS genuinely the same reply.
    assert!(matches!(
        plan(&inv, &delivered, "devbox", &[first], NOW)[0],
        Collected::Drop {
            why: "already delivered",
            ..
        }
    ));
}

/// THE HOST IS PART OF THE KEY, so one host's delivery cannot mask another's; and the BODY is, so
/// two different answers are two deliveries.
#[test]
fn the_delivery_key_separates_hosts_and_bodies() {
    let t = token("pmtui", 'a');
    let r = reply(&t, "same words", NOW);
    assert_ne!(delivery_key("devbox", &r), delivery_key("gpubox", &r));
    assert_ne!(
        delivery_key("devbox", &r),
        delivery_key("devbox", &reply(&t, "other words", NOW))
    );
    assert_eq!(
        delivery_key("devbox", &r),
        delivery_key("devbox", &reply(&t, "same words", NOW)),
        "the same reply keys the same, or nothing is ever deduped"
    );
}

/// EVERY REPLY IN ONE BATCH IS DECIDED, so a dropped one cannot hide the deliverable one behind it.
#[test]
fn a_mixed_batch_decides_each_reply_independently() {
    let good = token("pmtui", 'a');
    let planted = token("pmtui", 'f');
    let inv = invites(&[(good.as_str(), invite("devbox", "helper", "pmtui", NOW))]);
    let got = plan(
        &inv,
        &HashSet::new(),
        "devbox",
        &[
            reply(&planted, "forged", NOW),
            reply(&good, "real", NOW + 1),
        ],
        NOW,
    );
    assert_eq!(got.len(), 2, "{got:?}");
    assert!(matches!(got[0], Collected::Drop { .. }));
    assert!(matches!(got[1], Collected::Deliver(_)));
}

/// INVITATIONS ARE READ BY ENUMERATING, and a name that is not a token is ignored rather than
/// joined onto a path — the tokens this is asked about come from a far host's outbox.
#[test]
fn invites_are_loaded_from_disk_and_a_bad_name_is_ignored() {
    let dir = tempfile::tempdir().unwrap();
    let state = dir.path().join("state");
    let at = invite_dir(&state);
    std::fs::create_dir_all(&at).unwrap();

    let good = token("pmtui", 'a');
    let write = |name: &str, body: String| std::fs::write(at.join(name), body).unwrap();
    write(
        &format!("{good}.json"),
        serde_json::to_string(&invite("devbox", "helper", "pmtui", NOW)).unwrap(),
    );
    // Not a token, so not an invitation.
    write(
        "notatoken.json",
        serde_json::to_string(&invite("devbox", "helper", "pmtui", NOW)).unwrap(),
    );
    write("broken.json", "{{{".into());
    write("notes.txt", "ignored".into());

    let loaded = load_invites(&state);
    assert_eq!(loaded.len(), 1, "{loaded:?}");
    assert_eq!(loaded[&good].peer, "helper");

    // A missing directory is simply no invitations, not a failure.
    assert!(load_invites(&dir.path().join("absent")).is_empty());
}

/// EXPIRED INVITATIONS ARE PRUNED. The outbox has a 16-entry cap; this directory had none, so a
/// session that messaged peers all day kept a file per message for ever.
#[test]
fn prune_removes_only_what_can_no_longer_be_answered() {
    let dir = tempfile::tempdir().unwrap();
    let state = dir.path().join("state");
    let at = invite_dir(&state);
    std::fs::create_dir_all(&at).unwrap();

    let fresh = token("pmtui", 'a');
    let stale = token("pmtui", 'b');
    std::fs::write(
        at.join(format!("{fresh}.json")),
        serde_json::to_string(&invite("devbox", "helper", "pmtui", NOW)).unwrap(),
    )
    .unwrap();
    std::fs::write(
        at.join(format!("{stale}.json")),
        serde_json::to_string(&invite("devbox", "helper", "pmtui", NOW - INVITE_TTL_S - 1))
            .unwrap(),
    )
    .unwrap();
    // Unreadable: nobody can answer it either, so it goes.
    std::fs::write(at.join("junk.json"), "not json").unwrap();
    // Not ours: left alone.
    std::fs::write(at.join("notes.txt"), "keep").unwrap();

    assert_eq!(prune_invites(&state, NOW), 2);
    let left = load_invites(&state);
    assert_eq!(left.len(), 1);
    assert!(left.contains_key(&fresh), "{left:?}");
    assert!(
        at.join("notes.txt").exists(),
        "only our own files are pruned"
    );

    // Idempotent, and a missing directory prunes nothing rather than failing.
    assert_eq!(prune_invites(&state, NOW), 0);
    assert_eq!(prune_invites(&dir.path().join("absent"), NOW), 0);
}

/// AN EMPTY REPLY IS DROPPED, NOT DELIVERED. `message --reply` refuses empty text at the write, so
/// an empty outbox file is hand-planted, and delivering it spends one of a peer's turns on an
/// envelope with no body. Silently, unlike `DROP_TOO_LONG`: nothing a human wrote is lost.
/// Found by review — `fleet::fetch_outbox` stopped filtering these on the assumption this arm
/// already existed, and it did not.
#[test]
fn an_empty_reply_is_dropped_rather_than_typed_into_the_pane() {
    let t = token("pmtui", 'a');
    let inv = invites(&[(t.as_str(), invite("devbox", "helper", "pmtui", NOW))]);
    let got = plan(
        &inv,
        &HashSet::new(),
        "devbox",
        &[reply(&t, " \t \n ", NOW)],
        NOW,
    );
    assert_eq!(
        got,
        vec![Collected::Drop {
            token: t,
            why: "empty"
        }]
    );
}
