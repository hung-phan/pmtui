use super::*;
use ratatui::{Terminal, backend::TestBackend};

#[test]
fn the_empty_state_renders_at_80_and_100_columns() {
    let mut app = app_with(Vec::new(), UiMode::Normal);
    handle_key(&mut app, KeyCode::Char('3'), KeyModifiers::NONE);
    for (width, height) in [(80, 24), (100, 28)] {
        let mut terminal = Terminal::new(TestBackend::new(width, height)).unwrap();
        terminal.draw(|f| render(f, &app)).unwrap();
        let text = screen_text(&terminal);
        for want in [
            "SCHEDULER",
            "no scheduled tasks",
            "press n to add one",
            "Back",
        ] {
            assert!(text.contains(want), "{width}: {want}: {text}");
        }
    }
}
