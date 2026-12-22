//! What a reader could make of a receipt FILE, as distinct from what the job's lifecycle says.
//!
//! A receipt crosses versions — a child's dashboard writes it, a parent's CLI reads it — and
//! `read_receipt` answers one `Err` for every way that can go wrong. These tests pin which of those
//! ways is absence, which is a hold, and which is neither, because every caller's decision hangs off
//! that one classification.
//! → `docs/superpowers/specs/2026-12-22-unreadable-receipt-disposition.md`.

use std::fs;
use std::os::unix::fs::symlink;
use std::path::Path;

use tempfile::tempdir;

use super::*;

/// A receipt directory with `body` written at `id`'s receipt path.
fn dir_with(body: &str, id: &str) -> tempfile::TempDir {
    let d = tempdir().unwrap();
    fs::write(receipt_path(d.path(), id), body).unwrap();
    d
}

/// A receipt document with `extra` merged over the minimum a reader needs.
fn raw(id: &str, state: &str, extra: &str) -> String {
    format!(
        "{{\"schema_version\":{RECEIPT_SCHEMA_VERSION},\"request_id\":\"{id}\",\
         \"state\":\"{state}\",\"kind\":\"job\",\"updated_at\":1{extra}}}"
    )
}

/// ONLY `Missing` IS ABSENCE, and a reader that cannot look is not a reader that looked.
#[test]
fn an_absent_receipt_and_an_unreachable_directory_are_both_missing() {
    let d = tempdir().unwrap();

    assert_eq!(read_receipt_disposition(d.path(), ID), ReceiptRead::Missing);
    assert_eq!(
        read_receipt_disposition(&d.path().join("no-such-dir"), ID),
        ReceiptRead::Missing,
        "a directory this reader could not open says NOTHING about the id, and the caller's own \
         next write fails on the same fault with its own code"
    );
}

/// A STATE FROM A NEWER WRITER IS A HOLD, and the message names the word it used rather than
/// serde's list of every state this build knows.
#[test]
fn an_unknown_state_holds_and_names_itself() {
    let d = dir_with(&raw(ID, "paused_by_operator", ""), ID);

    let read = read_receipt_disposition(d.path(), ID);

    let ReceiptRead::Unsupported { detail } = &read else {
        panic!("a future state is unsupported, not {read:?}");
    };
    assert!(
        detail.contains("\"paused_by_operator\""),
        "the spelling is the one fact a parent can relay: {detail}"
    );
    assert_eq!(read.hold_reason(), Some(detail.as_str()));
}

/// AN UNKNOWN NESTED VALUE IS NOT AN UNKNOWN STATE. Replacing serde's message whenever `state` was a
/// string asserted a wrong cause for every other future value — `its state "failed" is not one this
/// build knows`, about a state this build knows perfectly well — and sent the operator to the wrong
/// repair, since an unknown nested code is not answered by the same thing a missing field is.
/// The design spec requires that an unknown nested `error.code` not obscure a known final state.
#[test]
fn a_future_nested_value_does_not_claim_the_state_is_unknown() {
    for (what, body) in [
        (
            "a future error code",
            raw(
                ID,
                "failed",
                ",\"error\":{\"code\":\"quota_exhausted\",\"message\":\"m\"}",
            ),
        ),
        (
            "a future next action",
            raw(
                ID,
                "done",
                ",\"next_action\":{\"kind\":\"escalate\",\"argv\":[\"x\"]}",
            ),
        ),
    ] {
        let d = dir_with(&body, ID);

        let read = read_receipt_disposition(d.path(), ID);

        let reason = read.hold_reason().unwrap_or_else(|| panic!("{what} holds"));
        assert!(
            !reason.contains("is not one this build knows"),
            "{what}: the STATE is known; it is the nested value that is not: {reason}"
        );
    }
}

/// A STATE IS CHECKED AS A VALUE, NOT BY RE-QUOTING IT. `raw_state` is already DECODED, so putting
/// quotes back around it let serde decode it a SECOND time: a file carrying `"do\\u006ee"` decodes
/// once to the literal nine characters `do\u006ee`, which is no variant — and the re-quoted form
/// rebuilt an escape that decodes to `done`. The state was then called KNOWN, so the short message
/// was skipped and serde's whole variant list came back, cut mid-word at the clamp. Found by a third
/// review of the fix that introduced the check.
#[test]
fn a_state_whose_escape_spells_a_known_one_is_still_unknown() {
    let body = format!(
        "{{\"schema_version\":{RECEIPT_SCHEMA_VERSION},\"request_id\":\"{ID}\",\
         \"state\":\"do\\\\u006ee\",\"kind\":\"job\",\"updated_at\":1}}"
    );
    let d = dir_with(&body, ID);

    let reason = read_receipt_disposition(d.path(), ID)
        .hold_reason()
        .map(str::to_string)
        .expect("a state no variant matches holds");

    assert!(
        reason.contains("is not one this build knows"),
        "the crafted escape must not pass for `done`: {reason}"
    );
    assert!(
        !reason.contains("expected one of"),
        "and serde's variant list must stay out of a parent's one line per child: {reason}"
    );
}

/// THE CLASSIFIER MIRRORS ITS READER'S ORDER. `read_receipt` checks the request id FIRST and
/// `unclaimed` second. Testing `unclaimed` first classified a receipt that is BOTH foreign and
/// `unclaimed` as `Illegal` — read as absence on purpose — so the broker claimed, launched, and
/// overwrote a file belonging to ANOTHER request.
#[test]
fn a_foreign_receipt_holds_even_when_it_also_carries_the_illegal_state() {
    for state in ["ready", "unclaimed"] {
        let d = dir_with(&raw(OTHER_ID, state, ""), ID);

        let read = read_receipt_disposition(d.path(), ID);

        assert!(
            matches!(read, ReceiptRead::Unreadable { .. }),
            "a receipt naming another request says nothing about this one and still speaks for the \
             id, whatever state it carries (state={state}): {read:?}"
        );
        assert!(read.hold_reason().is_some(), "state={state}");
    }
}

/// `unclaimed` STAYS ABSENCE, BY A MEASURED DECISION. A forged one would otherwise take a request id
/// for ever: `proves_staged` reads any state that is not `claimed` as proof a row was staged.
/// → `docs/decisions.md`, "an unclaimed request is reported, not omitted".
#[test]
fn a_receipt_carrying_unclaimed_is_illegal_and_does_not_hold() {
    let d = dir_with(&raw(ID, "unclaimed", ""), ID);

    let read = read_receipt_disposition(d.path(), ID);

    assert!(matches!(read, ReceiptRead::Illegal { .. }), "{read:?}");
    assert_eq!(
        read.hold_reason(),
        None,
        "holding on it would silently reverse the decision that put it in the enum"
    );
}

/// A DANGLING SYMLINK STILL OCCUPIES THE ID, because `read_receipt_disposition`'s own
/// "could not even look" arm is gated on `symlink_metadata` rather than on `exists`.
///
/// A REGRESSION PIN, NOT A FIX: this arm already behaved this way, and the `--status` double-listing
/// that `exists()` caused is pinned by `a_dangling_receipt_symlink_does_not_list_one_request_twice`
/// in `src/bin/pmtui/tests/spawn_cli.rs`, at the layer that had the defect. A third review caught
/// this doc comment claiming the other test's credit.
#[test]
fn a_dangling_symlink_at_the_receipt_path_is_a_hold_not_an_absence() {
    let d = tempdir().unwrap();
    let path = receipt_path(d.path(), ID);
    symlink(d.path().join("nothing-here.json"), &path).unwrap();
    assert!(!Path::new(&path).exists(), "the fixture is a DANGLING link");

    let read = read_receipt_disposition(d.path(), ID);

    assert!(
        read.hold_reason().is_some(),
        "a link this reader cannot follow is not a free id: {read:?}"
    );
}

/// A READABLE RECEIPT IS STILL READ. The point of a disposition is to classify the failures, not to
/// make the ordinary path conditional — and restoring a valid receipt must let processing resume.
#[test]
fn a_valid_receipt_is_understood_and_never_holds() {
    for state in [ReceiptState::Ready, ReceiptState::Done] {
        let d = tempdir().unwrap();
        write_receipt(d.path(), &receipt(ID, state)).unwrap();

        let read = read_receipt_disposition(d.path(), ID);

        assert_eq!(read.understood().map(|r| r.state), Some(state));
        assert_eq!(read.hold_reason(), None, "{state:?}");
    }
}
