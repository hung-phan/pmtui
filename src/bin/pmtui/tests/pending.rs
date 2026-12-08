//! The queued-action drains, which only tests run.
//!
//! THEY LIVED IN `main.rs` UNTIL 2026-12-08, and that was two problems in one. `AGENTS.md` says not
//! to grow a production source file with test scaffolding — and the coverage gate excludes
//! `/tests/` paths, so 54 lines of `#[cfg(test)]` helper were being measured as production code in
//! `main.rs`, with their untaken early-return arms counting against it.
//!
//! EACH TAKES ITS SIDE EFFECT AS A PARAMETER, which is why they exist: the real runner launches a
//! process, attaches a terminal or opens `$EDITOR`, and a test hands in a closure instead. The
//! queue itself and the `finish_*` half are production code and unchanged.

use super::*;

pub(crate) fn drain_pending_chat(app: &mut App, launch: impl FnOnce(&ChatReq) -> Result<bool>) {
    let Some(req) = app.pending_chat.take() else {
        return;
    };
    finish_pending_chat(app, &req.label, launch(&req));
}

pub(crate) fn drain_pending_create_chat(
    app: &mut App,
    launch: impl FnOnce(CreateChatReq) -> Result<bool>,
) {
    let Some(req) = app.pending_create_chat.take() else {
        return;
    };
    let label = req.label.clone();
    finish_pending_create_chat(app, &label, launch(req));
}

pub(crate) fn drain_pending_attach(
    app: &mut App,
    attach: impl FnOnce(&ProjectPaths, &str, &str) -> Result<()>,
) {
    let Some((id, session)) = app.pending_attach_loop.take() else {
        return;
    };
    let (label, attach_paths) = pending_attach_context(app, &id);
    let result = match attach_paths {
        Some(paths) => Some(attach(&paths, &app.socket, &session)),
        None => None,
    };
    finish_pending_attach(app, &label, result);
}

pub(crate) fn drain_pending_brief_edit(
    app: &mut App,
    edit: impl FnOnce(&str) -> Result<Option<String>>,
) {
    let Some(req) = app.pending_brief_edit.take() else {
        return;
    };
    let edited = edit(&req.goal);
    finish_pending_brief_edit(app, req, edited);
}

pub(crate) fn drain_pending_directive_edit(
    app: &mut App,
    edit: impl FnOnce(&str) -> Result<Option<String>>,
) {
    let Some(req) = app.pending_directive_edit.take() else {
        return;
    };
    let edited = edit(&req.current);
    finish_pending_directive_edit(app, req, edited);
}

pub(crate) fn drain_pending_send(app: &mut App, edit: impl FnOnce(&str) -> Result<Option<String>>) {
    let Some(req) = app.pending_send.take() else {
        return;
    };
    let edited = edit(&req.seed);
    finish_pending_send(app, req, edited);
}
