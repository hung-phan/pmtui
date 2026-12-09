//! A status line names a session by the name the screen shows.

use crate::app::naming::lead_with_name;

#[test]
fn a_leading_id_becomes_the_shown_name() {
    assert_eq!(
        lead_with_name("needs-review: paused", "needs-review", "Release Gate"),
        "Release Gate: paused"
    );
    assert_eq!(
        lead_with_name(
            "needs-review was already paused",
            "needs-review",
            "Release Gate"
        ),
        "Release Gate was already paused"
    );
    assert_eq!(
        lead_with_name("needs-review's state", "needs-review", "Release Gate"),
        "Release Gate's state"
    );
}

#[test]
fn only_a_whole_leading_word_is_renamed() {
    // `alpha` is a prefix of `alphabet`, which is another word and must survive.
    assert_eq!(lead_with_name("alphabet: x", "alpha", "A"), "alphabet: x");
    // Not at the start: the id inside a sentence is left for its own site to name.
    assert_eq!(
        lead_with_name("could not read alpha", "alpha", "A"),
        "could not read alpha"
    );
    // A row whose label IS its id changes nothing.
    assert_eq!(lead_with_name("alpha: x", "alpha", "alpha"), "alpha: x");
}

#[test]
fn the_shown_name_is_the_label_and_falls_back_to_the_id() {
    let mut v = super::agent_loop_view("needs-review");
    v.display_name = Some("Release Gate".into());
    let app = crate::tests::app_with(vec![v], crate::mode::UiMode::Normal);
    assert_eq!(app.shown_name(None, "needs-review"), "Release Gate");
    // The same id on ANOTHER host is another session; it is not on screen, so it keeps its id.
    assert_eq!(
        app.shown_name(Some("devbox"), "needs-review"),
        "needs-review"
    );
    assert_eq!(app.shown_name(None, "gone"), "gone");
}
