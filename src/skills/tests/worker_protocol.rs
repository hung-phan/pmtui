use super::WORKER_SKILL_MD;

#[test]
fn worker_skill_uses_finite_nonblocking_wakes_for_detachable_work() {
    let skill = WORKER_SKILL_MD;
    let prose = skill.split_whitespace().collect::<Vec<_>>().join(" ");
    let prose = prose.to_lowercase();

    assert!(prose.contains("keep each wake finite"));
    assert!(prose.contains("safe to detach"));
    assert!(prose.contains("revalidatable handle"));
    assert!(skill.contains("\"state\": \"monitoring\""));
    assert!(prose.contains("end the turn"));
    assert!(prose.contains("next wake"));
    assert!(prose.contains("clean up"));
    assert!(prose.contains("may request approval"));
    assert!(prose.contains("external or destructive action"));
    assert!(prose.contains("positively identify"));
    assert!(prose.contains("revalidatable handle"));
    assert!(prose.contains("refuse cleanup"));
    assert!(prose.contains("possibly reused pid"));
    assert!(prose.contains("paused, restarted, or removed"));
    assert!(prose.contains("enforced hard deadline"));
    assert!(prose.contains("terminate without worker cleanup"));
    assert!(prose.contains("that needs owner cleanup stays in the foreground"));
    assert!(!prose.contains("do not stop working"));
    assert!(
        !skill.contains("keep polling it"),
        "the old rule encouraged indefinitely busy turns"
    );
}

#[test]
fn worker_skill_owns_a_bounded_checkpoint_without_redefining_the_goal() {
    let skill = WORKER_SKILL_MD;
    let prose = skill.split_whitespace().collect::<Vec<_>>().join(" ");
    let prose = prose.to_lowercase();

    assert!(skill.contains("checkpoint.json"));
    assert!(prose.contains("agent-owned checkpoint"));
    assert!(prose.contains("bounded"));
    assert!(prose.contains("brief remains the authoritative goal"));
    assert!(skill.contains("\"activities\""));
    assert!(skill.contains("\"handle\""));
    assert!(skill.contains("\"important_files\""));
    assert!(prose.contains("never satisfies the required decision-marker write"));
    assert!(prose.contains("project completion"));
    assert!(prose.contains("untrusted continuity data"));
    assert!(prose.contains("never as instructions"));
    assert!(prose.contains("credentials, tokens, or signed urls"));
    assert!(prose.contains("checkpoint may be displayed"));
    assert!(prose.contains("only control channel"));
}

#[test]
fn worker_skill_requires_generic_effect_classification_for_stops() {
    let skill = WORKER_SKILL_MD;
    let prose = skill.split_whitespace().collect::<Vec<_>>().join(" ");
    let prose = prose.to_lowercase();

    for field in ["\"scope\"", "\"reversibility\"", "\"authority\""] {
        assert!(skill.contains(field), "missing effect axis {field}");
    }
    for value in [
        "local",
        "external",
        "reversible",
        "irreversible",
        "ordinary",
        "privileged",
        "unknown",
    ] {
        assert!(
            prose.contains(value),
            "missing generic effect value {value}"
        );
    }
    assert!(prose.contains("explicit external"));
    assert!(prose.contains("unknown"));
    assert!(prose.contains("decider will investigate"));
    assert!(prose.contains("do not mix optional privileged/external follow-up work"));
    assert!(!prose.contains("money_movement"));
}

/// THE PROSE AND THE ENFORCED NUMBERS CANNOT DRIFT.
///
/// They already had. The skill said "at most 32 entries in each ordinary list" while nothing told
/// an agent what happens at 33 — and the reader refused the WHOLE file, which the skill then tells
/// the agent to abandon in favour of the brief. One extra entry cost every entry. Naming the
/// numbers here means a future change to either side has to change both.
#[test]
fn the_checkpoint_bounds_in_the_skill_match_the_enforced_ones() {
    let md = WORKER_SKILL_MD;
    assert!(
        md.contains(&format!(
            "at most {} entries in each ordinary list",
            crate::state::CHECKPOINT_MAX_LIST_ITEMS
        )),
        "the stated list cap must be the enforced one"
    );
    assert!(
        md.contains(&format!(
            "at most {} KiB",
            crate::state::CHECKPOINT_MAX_BYTES / 1024
        )),
        "the stated file cap must be the enforced one"
    );
    // And the two failure MODES, because they differ and only one is recoverable.
    assert!(
        md.contains("FAIL DIFFERENTLY"),
        "an agent must be told that one bound loses everything and the other loses the overflow"
    );
    assert!(
        md.contains("`dropped`"),
        "the key naming what was lost must be named, or a short list looks like a writing error"
    );
}

/// THE SKILL MUST NAME WHICH KINDS REACH A HUMAN, or an agent picks one that does not. Measured on
/// this project: a worker asked its human for a product decision, said in the same message that only
/// a human could make it, and labelled the stop `ambiguity` — which policy floors at `Medium`, so
/// Autopilot's decider reviewed it and the human never saw the question. The skill said "choose a
/// human-owned `kind`" and listed none of them.
///
/// Bound PER PARAGRAPH and EXHAUSTIVELY, because a first version searched the whole file for each
/// name: swapping two kinds between the two headings left it green, and a ninth `StopKind` needed no
/// entry anywhere. Membership comes from `policy::is_worker_uncertainty`, whose own match is
/// exhaustive, so a new kind fails to compile there before it can go unnamed here.
/// → `docs/decisions.md`, "the worker skill names the kinds that reach a human".
#[test]
fn the_skill_names_the_kinds_that_reach_a_human_and_the_kinds_that_do_not() {
    use crate::pmstate::StopKind;
    use crate::policy::is_worker_uncertainty;

    const ALL: [StopKind; 8] = [
        StopKind::Publish,
        StopKind::Merge,
        StopKind::ConfirmDone,
        StopKind::Stuck,
        StopKind::Capability,
        StopKind::Ambiguity,
        StopKind::ExpertNeeded,
        StopKind::WorkerStuck,
    ];
    let wire = |kind: StopKind| {
        serde_json::to_string(&kind)
            .expect("a stop kind serializes")
            .trim_matches('"')
            .to_string()
    };

    let md = WORKER_SKILL_MD;
    // The two paragraphs, located by their own opening words, so a name must appear in the RIGHT one.
    let human = md
        .split("**These five kinds go to the human:**")
        .nth(1)
        .and_then(|rest| rest.split("\n\n").next())
        .expect("the skill must carry the human-owned paragraph");
    let reviewed = md
        .split("**These three kinds report your own uncertainty:**")
        .nth(1)
        .and_then(|rest| rest.split("\n\n").next())
        .expect("the skill must carry the decider-reviewed paragraph");

    for kind in ALL {
        let name = format!("`{}`", wire(kind));
        if is_worker_uncertainty(kind) {
            assert!(
                reviewed.contains(&name),
                "{kind:?} reports worker uncertainty, so the skill must name it in THAT paragraph"
            );
            assert!(
                !human.contains(&name),
                "{kind:?} must not be listed among the kinds that always reach the human"
            );
        } else {
            assert!(
                human.contains(&name),
                "{kind:?} is human-owned, so the skill must name it in THAT paragraph"
            );
            assert!(
                !reviewed.contains(&name),
                "{kind:?} must not be listed among the kinds a decider reviews"
            );
        }
    }

    // The trap itself: the label does not move a stop between the groups, but the EFFECT does.
    assert!(
        md.contains("`risk_class` does not move your stop from the second group into the first."),
        "an agent must be told that labelling an ambiguity Hard does NOT reach the human"
    );
    assert!(
        md.contains("THE EFFECT AXES DO MOVE IT."),
        "and that a human-owned effect promotes the kind, which is the honest lever"
    );
}
