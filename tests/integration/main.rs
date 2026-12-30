//! The `integration` test target: the things the harness can only be proven to do
//! against REAL substrate — a real `tmux` server on a private `-L` socket, a real
//! `pmd`, a real `pmtui` driven with real keystrokes. The plain tests need nothing
//! but a `tmux` binary; the `#[ignore]`d ones are the acceptance suite, run with
//! `cargo test --test integration -- --ignored --test-threads=1`.
//!
//! `probe`, `keystrokes`, `stubs`, `seed` and `pmtui_fixture` are the shared fixture
//! layer; every other module is one thing being proven.

mod audit_tabs;
mod autopilot_dial;
mod codex_identity;
mod conversation_fork;
mod create_form;
mod decider_bench;
mod decider_visibility;
mod direct_dispatch;
mod doctor;
mod driver;
mod enter_routing;
mod fixture_reaper;
mod indicators;
mod job_scheduler;
mod keystrokes;
#[cfg(target_os = "linux")]
mod message_cli;
mod needy_notify;
mod nonblocking_checkpoint;
mod nudge_judge;
mod pane_reading;
#[cfg(target_os = "linux")]
mod pdeathsig;
mod pmd_refresh;
mod pmtui_fixture;
mod preview_scroll;
mod probe;
mod scheduler_server;
mod seed;
mod send_keys;
mod send_message;
mod session_fork;
mod session_restart;
mod session_switcher;
mod settings_theme;
mod settings_update;
mod single_instance;
mod spawn;
mod stubs;
mod terminal_handoff;
// The library's `make_executable`. It is `#[cfg(test)]` inside the lib crate, so this target
// cannot `use` it; reached by path rather than copied a third time.
#[path = "../../src/state/test_support.rs"]
mod test_support;
mod ui_gallery;
