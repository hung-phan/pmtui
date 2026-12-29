//! The `3 Scheduler` view.

use crate::*;

pub(crate) fn render_schedule(f: &mut Frame, app: &App, area: Rect) {
    if area.width < MIN_W || area.height < MIN_H {
        render_too_small(f, area);
        return;
    }
    let [status, body, keybar] = Layout::vertical([
        Constraint::Length(1),
        Constraint::Min(0),
        Constraint::Length(1),
    ])
    .areas(area);
    render_status_bar(f, app, status);
    let block = Block::bordered()
        .border_style(attention::rule())
        .title(" SCHEDULER ")
        .title_style(attention::pane_title());
    let inner = block.inner(body);
    f.render_widget(block, body);
    let [middle] = Layout::vertical([Constraint::Length(2)])
        .flex(Flex::Center)
        .areas(inner);
    let empty = vec![
        Line::styled("no scheduled tasks", Style::default().fg(attention::text())),
        Line::styled("press n to add one", attention::text_dim()),
    ];
    f.render_widget(Paragraph::new(empty).centered(), middle);
    render_keybar(f, app, keybar);
}
