//! The message protocol's pure parts: what the recipient reads, and the bound a sender cannot
//! opt out of.

use super::*;

const NOW: Epoch = 1_700_000_000;

/// THE RECIPIENT CANNOT OTHERWISE TELL AN AGENT FROM ITS HUMAN. A message arrives as an
/// ordinary user turn, so the frame is the only thing that says who is asking — and it carries
/// the command that answers, which is what makes a reply need no documentation.
#[test]
fn the_envelope_names_the_sender_and_how_to_reply_and_keeps_the_text_intact() {
    let framed = envelope(
        "start-up",
        Reply::ToPeer("start-up"),
        2,
        "rerun the Ray GPU pair",
    );
    assert!(framed.contains("message from session start-up"));
    assert!(
        framed.contains("pmtui message --to start-up"),
        "the reply command must name the SENDER: {framed}"
    );
    assert!(framed.contains("hop 2/6"), "{framed}");
    assert!(
        framed.ends_with("rerun the Ray GPU pair"),
        "the message is last and unaltered: {framed}"
    );
    // The frame is a prefix, so a multi-line message keeps its own shape below it.
    let multi = envelope("a", Reply::ToPeer("a"), 1, "line one\nline two");
    assert!(multi.ends_with("line one\nline two"), "{multi}");
}

/// A BOUND THE SENDER CANNOT OPT OUT OF. Two driven agents answering each other politely is an
/// unattended token fire, and a hop count carried in the envelope would be reset by an agent
/// that simply omits the flag — so the count lives in the sender's own state and is enforced here.
#[test]
fn hops_count_up_to_the_limit_then_refuse() {
    let mut ledger = None;
    for expected in 1..=HOP_MAX {
        let hops = next_hop(ledger, NOW).expect("under the limit");
        assert_eq!(hops.count, expected);
        assert_eq!(hops.opened_at, NOW, "the window keeps its original start");
        ledger = Some(hops);
    }
    assert!(
        next_hop(ledger, NOW).is_none(),
        "the {HOP_MAX}th send is the last one inside a window"
    );
}

#[test]
fn a_quiet_window_starts_the_count_over() {
    let exhausted = Hops {
        count: HOP_MAX,
        opened_at: NOW,
    };
    // One second early is still the same conversation.
    assert!(next_hop(Some(exhausted), NOW + HOP_WINDOW_S - 1).is_none());
    // Once the window has passed, this is a NEW conversation and not hop 7 of the old one.
    let fresh = next_hop(Some(exhausted), NOW + HOP_WINDOW_S).expect("a new window");
    assert_eq!((fresh.count, fresh.opened_at), (1, NOW + HOP_WINDOW_S));
}

/// AN ADDRESS IS `id` OR `id@host`, and the host part may itself be an ssh target (`user@machine`),
/// so the split is on the FIRST `@` only.
#[test]
fn an_address_splits_on_the_first_at_and_keys_the_hop_ledger_by_the_whole_thing() {
    let local = Address::parse("bot");
    assert_eq!(local.id, "bot");
    assert_eq!(local.host, None);
    assert_eq!(local.as_key(), "bot");

    let remote = Address::parse("bot@devbox");
    assert_eq!(remote.id, "bot");
    assert_eq!(remote.host.as_deref(), Some("devbox"));
    assert_eq!(remote.as_key(), "bot@devbox");

    // An ssh target as the host part: everything after the first `@` is the machine.
    let ssh = Address::parse("bot@phahng@dev-dsk.example.com");
    assert_eq!(ssh.id, "bot");
    assert_eq!(ssh.host.as_deref(), Some("phahng@dev-dsk.example.com"));

    // A SEPARATE BUDGET PER MACHINE: six sends to `bot@devbox` must not spend `bot`'s.
    assert_ne!(
        Address::parse("bot").as_key(),
        Address::parse("bot@devbox").as_key()
    );

    // A dangling `@` names no machine, and the whole string stays the id so the caller's
    // "no session with that id" reports what was actually typed.
    for odd in ["@bot", "bot@", "@"] {
        let a = Address::parse(odd);
        assert_eq!(a.host, None, "{odd}");
        assert_eq!(a.id, odd, "{odd}");
    }
}

/// THE REPLY LINE IS WHERE THE `(host, id)` COLLISION WOULD LAND IN THE MESSAGING LAYER. A
/// cross-host envelope saying `--to <bare id>` tells the recipient to run that in ITS OWN
/// registry, so a machine holding a session of the sender's name would take the reply to the WRONG
/// session with no error. And `--to <id>@<host>` is no better: the sender cannot know what the
/// recipient's own `hosts` calls this machine, and usually cannot be reached from there at all. So
/// a cross-host reply uses a TOKEN, and `--to` never appears.
#[test]
fn a_cross_host_envelope_hands_a_token_and_never_a_to_address() {
    let framed = envelope(
        "pmtui",
        Reply::WithToken("pmtui.0123456789abcdef"),
        1,
        "run the suite",
    );
    assert!(
        framed.contains("--reply pmtui.0123456789abcdef"),
        "the reply must carry the token: {framed}"
    );
    assert!(
        !framed.contains("--to"),
        "`--to` would resolve in the RECIPIENT's registry: {framed}"
    );
    assert!(framed.ends_with("run the suite"), "{framed}");

    // Same fleet: a reply IS a send back, so the id is right and the token would be noise.
    let local = envelope("pmtui", Reply::ToPeer("pmtui"), 1, "run the suite");
    assert!(local.contains("--to pmtui"), "{local}");
    assert!(!local.contains("--reply"), "{local}");

    // No route home: say so rather than print a command that cannot work.
    let none = envelope("pmtui", Reply::None, 1, "run the suite");
    assert!(
        !none.contains("--to") && !none.contains("--reply"),
        "{none}"
    );
    assert!(
        none.contains("no reply route"),
        "and it must say why: {none}"
    );
    assert!(none.ends_with("run the suite"), "{none}");
}

/// THE TOKEN ROUTES A REPLY AND PROVES IT WAS INVITED. `<id>.<nonce>`: the id says which local
/// pane, and the nonce means only a reply to a message actually sent is accepted — without it any
/// host could drop a file naming a session and have text typed into that pane. Split on the LAST
/// dot, because a session id is a sanitized folder name and may contain dots itself.
#[test]
fn a_reply_token_round_trips_and_refuses_anything_that_is_not_one() {
    let t = ReplyToken::mint("pmtui", "0123456789abcdef".into());
    assert_eq!(t.as_str(), "pmtui.0123456789abcdef");
    assert_eq!(ReplyToken::parse(&t.as_str()), Some(t.clone()));

    // An id with dots keeps all of them: only the nonce is taken off the end.
    let dotted = ReplyToken::mint("my.proj.v2", "abcdefabcdef0123".into());
    let back = ReplyToken::parse(&dotted.as_str()).expect("parses");
    assert_eq!(back.id, "my.proj.v2");
    assert_eq!(back.nonce, "abcdefabcdef0123");

    // REFUSED, each for its own reason — the far side must fail loudly rather than write an
    // outbox entry no poller will ever match.
    for bad in [
        "pmtui",                   // no nonce at all
        "pmtui.",                  // empty nonce
        ".0123456789abcdef",       // no id
        "pmtui.0123456789abcde",   // nonce too short
        "pmtui.0123456789abcdef0", // nonce too long
        "pmtui.0123456789abcdeZ",  // not hex
        "",
    ] {
        assert_eq!(ReplyToken::parse(bad), None, "{bad:?} must not parse");
    }
}

/// A NONCE IS 16 HEX = 64 BITS. Stated here against the constant, because the envelope's reply
/// line has to stay one line and a future widening would silently wrap it.
#[test]
fn the_nonce_width_is_the_one_the_parser_enforces() {
    assert_eq!(NONCE_HEX_LEN, 16);
    let ok = "f".repeat(NONCE_HEX_LEN);
    assert!(ReplyToken::parse(&format!("bot.{ok}")).is_some());
}

/// A well-formed token, built through the constructor rather than written as a literal — a
/// `token: "<hex>"` line trips the repo's secret scanner, and rightly: that is what a credential
/// assignment looks like.
fn sample_token() -> String {
    ReplyToken::mint("bot", "f".repeat(NONCE_HEX_LEN)).as_str()
}

/// AN OUTBOX ENTRY IS REFUSED AT WRITE TIME, so the far agent is told rather than discovering
/// later that nothing arrived. The bounds are stated here against the constants, because a reply
/// is one turn of prose and past that the file is being used as a transport.
#[test]
fn an_outbox_reply_refuses_empty_oversized_and_untokened_text() {
    let ok = OutboxReply {
        token: sample_token(),
        from: "peer".into(),
        text: "the suite is green".into(),
        at: NOW,
    };
    assert_eq!(ok.refusal(), None);

    let empty = OutboxReply {
        text: "   \n ".into(),
        ..ok.clone()
    };
    assert!(empty.refusal().unwrap().contains("needs text"));

    let big = OutboxReply {
        text: "x".repeat(OUTBOX_TEXT_MAX + 1),
        ..ok.clone()
    };
    let why = big.refusal().expect("refused");
    assert!(why.contains(&OUTBOX_TEXT_MAX.to_string()), "{why}");
    // Exactly at the bound is allowed — the limit is inclusive, and an off-by-one here would
    // refuse a reply the agent was told it could send.
    let at_bound = OutboxReply {
        text: "x".repeat(OUTBOX_TEXT_MAX),
        ..ok.clone()
    };
    assert_eq!(at_bound.refusal(), None);

    // NOT A TOKEN: accepting this would write an entry no collector can match.
    let bogus = OutboxReply {
        token: "just-a-name".to_string(),
        ..ok.clone()
    };
    assert!(bogus.refusal().unwrap().contains("not a reply token"));
}

/// AN INVITATION EXPIRES. A reply an hour later is a new topic, not a continuation, and typing it
/// into a pane whose conversation has moved on is worse than dropping it.
#[test]
fn a_reply_invitation_closes_after_its_window() {
    let invite = ReplyInvite {
        host: "devbox".into(),
        peer: "bot".into(),
        from: "pmtui".into(),
        at: NOW,
    };
    assert!(invite.is_open(NOW));
    assert!(invite.is_open(NOW + INVITE_TTL_S - 1));
    assert!(
        !invite.is_open(NOW + INVITE_TTL_S),
        "the bound is exclusive"
    );
    // A clock that went backwards must not reopen a closed invitation forever.
    assert!(invite.is_open(NOW - 10));
}

// ---- the duplex channel's wire format ---------------------------------------------------

/// ONE JSON OBJECT PER LINE, BOTH WAYS, and the frames round-trip. A tagged enum, so an unknown
/// `kind` from a newer far binary fails to parse rather than silently matching the wrong arm.
#[test]
fn serve_frames_round_trip_one_line_each() {
    let ready = ServeLine::Ready {
        protocol: SERVE_PROTOCOL,
    };
    let line = ready.to_line();
    assert!(line.ends_with('\n'), "one line, newline included: {line:?}");
    assert_eq!(line.matches('\n').count(), 1, "exactly one: {line:?}");
    assert_eq!(
        serde_json::from_str::<ServeLine>(line.trim()).unwrap(),
        ready
    );

    let reply = OutboxReply {
        token: ReplyToken::mint("pmtui", "a".repeat(NONCE_HEX_LEN)).as_str(),
        from: "helper".into(),
        text: "the suite is green".into(),
        at: 1_700_000_000,
    };
    let framed = ServeLine::Reply {
        reply: reply.clone(),
    };
    let line = framed.to_line();
    assert_eq!(
        line.matches('\n').count(),
        1,
        "a reply is ONE line: {line:?}"
    );
    assert_eq!(
        serde_json::from_str::<ServeLine>(line.trim()).unwrap(),
        framed,
        "the WHOLE record crosses, so the client needs no second round trip"
    );

    let ack = ClientLine::Ack {
        token: reply.token.clone(),
    };
    assert_eq!(ClientLine::parse(&ack.to_line()).unwrap(), ack);
}

/// A REPLY WITH A NEWLINE IN IT IS STILL ONE LINE. Prose is what this carries, so a multi-line
/// answer is the normal case — and if it broke the framing the next frame would be unreadable.
#[test]
fn a_multi_line_reply_stays_one_frame() {
    let framed = ServeLine::Reply {
        reply: OutboxReply {
            token: ReplyToken::mint("pmtui", "b".repeat(NONCE_HEX_LEN)).as_str(),
            from: "helper".into(),
            text: "first line\nsecond line\n\nand a blank one above".into(),
            at: 1,
        },
    };
    let line = framed.to_line();
    assert_eq!(
        line.matches('\n').count(),
        1,
        "the body's newlines must be escaped, not framed: {line:?}"
    );
    assert_eq!(
        serde_json::from_str::<ServeLine>(line.trim()).unwrap(),
        framed
    );
}

/// AN UNREADABLE CLIENT FRAME IS `None`, NEVER A PANIC AND NEVER A KILL. A far `serve` that died
/// on a frame it could not parse would cost the dashboard its channel for every session on that
/// host — so the loop must be able to skip one line and carry on.
#[test]
fn an_unreadable_client_frame_is_refused_not_fatal() {
    for bad in [
        "",
        "   ",
        "not json",
        "{}",
        r#"{"kind":"nack","token":"x"}"#,
        r#"{"kind":"ack"}"#,
        "null",
        "[]",
    ] {
        assert!(ClientLine::parse(bad).is_none(), "{bad:?} must not parse");
    }
}
