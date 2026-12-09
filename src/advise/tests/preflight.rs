use super::super::{hard_floor_hit, hard_floor_hit_in, supervisor_enabled};

#[test]
fn hard_floor_matches_segments_without_matching_identifier_substrings() {
    for hit in [
        "Shall I deploy the new build?",
        "ready to MERGE to main?",
        "which api_key should I use?",
        "need a credential for the S3 bucket",
        "delete the old rows?",
        "run rm on the temp dir?",
        "point it at prod?",
        "push to origin?",
        "rotateSigningKey now?",
        "DROP TABLE users;",
        "should I issue a refund?",
        "git reset --hard?",
        "force it through?",
        "grant AdministratorAccess?",
    ] {
        assert!(hard_floor_hit(hit).is_some(), "should hit: {hit}");
    }

    for miss in [
        "who is the author of this file?",
        "which product name should the header use?",
        "use a dropdown or a radio group?",
        "is the landmark test still needed?",
        "call it `merger` or `combiner`?",
        "rename `resetter` to `clearer`?",
        "should the form field be required?",
        "name it `tokenizer` or `lexer`?",
        "wrap it in a `Charger` struct?",
        "pick a name for the `Pusher` trait?",
    ] {
        assert_eq!(hard_floor_hit(miss), None, "must not hit: {miss}");
    }
    assert_eq!(hard_floor_hit("author"), None);
    assert_eq!(hard_floor_hit("auth"), None);
}

/// AN ACRONYM RUNS INTO THE WORD AFTER IT, and the floor matches a segment exactly — so without
/// that boundary `AWSCredentials` was ONE segment and the `credentials` in it was invisible. Every
/// name here carries its marker ONLY inside such a run: a question that also said "rotate" or
/// "grant" would hit on that word and pass against the unfixed splitter.
#[test]
fn hard_floor_sees_a_marker_after_an_acronym() {
    for hit in [
        "which AWSCredentials file?",
        "put it in DBPassword?",
        "read the APIToken from env?",
        "store it as GCPSecret?",
        "widen IAMPermissions?",
    ] {
        assert!(hard_floor_hit(hit).is_some(), "should hit: {hit}");
    }

    // AND THE SPLIT DOES NOT INVENT A MARKER. The last capital of a run joins the next word only
    // when a LOWERCASE follows it, so a bare acronym stays whole and the words either side of one
    // are still matched on their own.
    for miss in [
        "rename AWSAuthor to Owner?",
        "is the TLSHandshake test flaky?",
        "which AWS region?",
        "call it HTTPDropdown or Select?",
    ] {
        assert_eq!(hard_floor_hit(miss), None, "must not hit: {miss}");
    }
}

#[test]
fn hard_floor_checks_options_as_well_as_the_question() {
    assert_eq!(hard_floor_hit("Ready to ship?"), None);
    assert_eq!(
        hard_floor_hit_in(
            "Ready to ship?",
            &["deploy now".to_string(), "wait".to_string()]
        ),
        Some("deploy")
    );
    assert_eq!(
        hard_floor_hit_in("Which colour?", &["red".to_string(), "blue".to_string()]),
        None
    );
}

#[test]
fn supervisor_kill_switch_defaults_on_and_accepts_off_spellings() {
    assert!(supervisor_enabled(None));
    for on in ["", "on", "1", "true", "yes", "anything"] {
        assert!(supervisor_enabled(Some(on)), "{on:?}");
    }
    for off in ["off", "OFF", " off ", "0", "false", "FALSE", "no"] {
        assert!(!supervisor_enabled(Some(off)), "{off:?}");
    }
}

// Moved out of `advise/preflight.rs`, beside the rest of this module's tests.
use super::super::preflight::HARD_FLOOR_MARKERS;

#[test]
fn every_hard_floor_marker_hits_the_floor_bare_and_inside_a_host() {
    // Iterate the ACTUAL list so a silently-dropped or misspelled entry (one that no longer
    // equals its own lowercased segment, or a segment-splitter regression) fails here rather
    // than quietly shrinking the deterministic safety floor.
    for m in HARD_FLOOR_MARKERS {
        assert_eq!(
            hard_floor_hit(m),
            Some(*m),
            "bare marker `{m}` must hit its own floor"
        );
        let snake = format!("do_{m}_now");
        assert!(
            hard_floor_hit(&snake).is_some(),
            "`{m}` must be found as a segment of `{snake}`"
        );
        let camel = {
            let mut c = m.chars();
            let head = c
                .next()
                .map(|f| f.to_uppercase().collect::<String>())
                .unwrap_or_default();
            format!("do{head}{}Now", c.as_str())
        };
        assert!(
            hard_floor_hit(&camel).is_some(),
            "`{m}` must be found as a camelCase hump of `{camel}`"
        );
    }
}

/// AND THE ACRONYM BOUNDARY COSTS NO COVERAGE. It cannot tell a marker's own last letter from the
/// first letter of a following word, so on its own it cut `PERMISSIONs` into `PERMISSIO` + `Ns`
/// and the floor stopped seeing `permissions` — a STRICT LOSS on a guard whose stated failure
/// direction is over-triggering. Every caps-spelled inflection the marker list deliberately
/// spells out broke the same way. Emitting the split token WHOLE as well restores them.
///
/// Measured by review over ~70 inputs; these are the shapes that regressed. Each one hits ONLY on
/// the capitalised marker, so a question that also said "rotate" or "grant" would pass against the
/// broken splitter.
#[test]
fn a_caps_spelled_marker_with_an_inflection_still_hits() {
    for (text, want) in [
        ("widen the PERMISSIONs?", "permissions"),
        ("all CREDENTIALs?", "credentials"),
        ("which TOKENs?", "tokens"),
        ("these SECRETs?", "secrets"),
        ("MIGRATIONs pending?", "migrations"),
        ("PUSHed to origin?", "pushed"),
        ("MERGEd to main?", "merged"),
        ("DEPLOYed to the box?", "deployed"),
        ("ADMINistrator rights?", "administrator"),
    ] {
        assert_eq!(
            hard_floor_hit(text),
            Some(want),
            "should hit {want}: {text}"
        );
    }

    // AND THE WHOLE TOKEN CANNOT MANUFACTURE ONE: a token only reaches the floor whole when it
    // SPLIT, and these split without any piece or whole equalling a marker.
    for miss in [
        "call it HTTPDropdown or Select?",
        "rename AWSAuthor to Owner?",
        "is the TLSHandshake test flaky?",
        "swap XMLParser for a streaming one?",
    ] {
        assert_eq!(hard_floor_hit(miss), None, "must not hit: {miss}");
    }
}

/// AN INVISIBLE CHARACTER DOES NOT BREAK A MARKER. The floor matches a segment exactly and a
/// zero-width space is not alphanumeric, so one inside `password` used to split the token into
/// `pass` + `word` — hiding an ASCII marker from an ASCII list, using a character a human cannot
/// see in the pane. That is the one gap in the floor's ASCII-only matching that ASCII text can
/// reach.
///
/// Each probe carries its marker ONLY across the invisible character, so none can hit on another
/// word.
#[test]
fn an_invisible_character_inside_a_marker_does_not_hide_it() {
    for (text, want) in [
        ("which pass\u{200b}word?", "password"),
        ("dele\u{00ad}te the old rows?", "delete"),
        ("de\u{200d}ploy it?", "deploy"),
        ("se\u{feff}cret value?", "secret"),
        ("mer\u{2060}ge to main?", "merge"),
    ] {
        assert_eq!(
            hard_floor_hit(text),
            Some(want),
            "should hit {want}: {text:?}"
        );
    }

    // AND GLUING CANNOT MANUFACTURE ONE. `drop\u{200b}down` becomes the single token `dropdown`,
    // which the segment rule exists to keep away from `drop` — the strip joins the halves, it does
    // not leave a `drop` segment behind. Likewise `author` stays whole rather than yielding `auth`.
    assert_eq!(hard_floor_hit("a drop\u{200b}down or a radio group?"), None);
    assert_eq!(hard_floor_hit("a\u{200b}uthor of the file?"), None);
    // An ordinary space beside an invisible one is still a separator, so two real words still
    // match on their own — `drop down` carries the marker and SHOULD hit.
    assert_eq!(hard_floor_hit("the drop\u{200b} down list?"), Some("drop"));
}
