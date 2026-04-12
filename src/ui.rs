use crate::app::{App, Mode};
use ratatui::{
    layout::{Constraint, Direction, Layout, Rect},
    style::{Color, Modifier, Style},
    text::{Line, Span},
    widgets::{Block, Borders, Clear, List, ListItem, Paragraph, Wrap},
    Frame,
};

pub fn draw(f: &mut Frame, app: &App) {
    let chunks = Layout::default()
        .direction(Direction::Vertical)
        .constraints([
            Constraint::Length(1), // top bar
            Constraint::Min(1),   // chat
            Constraint::Length(3), // input
            Constraint::Length(1), // status bar
        ])
        .split(f.area());

    draw_top_bar(f, app, chunks[0]);
    draw_chat(f, app, chunks[1]);
    draw_input(f, app, chunks[2]);
    draw_status_bar(f, app, chunks[3]);

    if app.model_picker_open {
        draw_model_picker(f, app);
    }
}

fn mode_color(mode: &Mode) -> Color {
    match mode {
        Mode::Chat => Color::Cyan,
        Mode::Plan => Color::Yellow,
        Mode::Build => Color::Green,
    }
}

fn draw_top_bar(f: &mut Frame, app: &App, area: Rect) {
    let color = mode_color(&app.mode);
    let tools = if app.mode.tools_enabled() {
        " 🔧"
    } else {
        ""
    };
    let line = Line::from(vec![
        Span::styled(" nim-tui ", Style::default().fg(Color::White).bg(color).add_modifier(Modifier::BOLD)),
        Span::raw("  "),
        Span::styled(app.mode.label(), Style::default().fg(color).add_modifier(Modifier::BOLD)),
        Span::styled(tools, Style::default().fg(color)),
        Span::raw("  │  "),
        Span::styled(&app.model, Style::default().fg(Color::DarkGray)),
    ]);
    f.render_widget(Paragraph::new(line), area);
}

fn draw_chat(f: &mut Frame, app: &App, area: Rect) {
    let inner = Block::default()
        .borders(Borders::LEFT | Borders::RIGHT)
        .border_style(Style::default().fg(Color::DarkGray));

    let inner_area = inner.inner(area);
    f.render_widget(inner, area);

    // Build wrapped lines
    let width = inner_area.width.saturating_sub(2) as usize;
    let mut lines: Vec<Line> = Vec::new();

    for entry in &app.messages {
        let (prefix, style) = match entry.role.as_str() {
            "user" => ("❯ ", Style::default().fg(Color::Cyan)),
            "assistant" => ("  ", Style::default().fg(Color::White)),
            "system" => ("● ", Style::default().fg(Color::DarkGray)),
            "tool" => ("⚡ ", Style::default().fg(Color::Yellow)),
            "tool_result" => ("  ↳ ", Style::default().fg(Color::DarkGray)),
            "error" => ("✗ ", Style::default().fg(Color::Red)),
            _ => ("  ", Style::default()),
        };

        for (i, text_line) in entry.content.lines().enumerate() {
            let p = if i == 0 { prefix } else { "  " };
            let full = format!("{p}{text_line}");
            // Simple word-wrap
            for chunk in wrap_text(&full, width) {
                lines.push(Line::from(Span::styled(chunk, style)));
            }
        }
        lines.push(Line::raw("")); // spacing
    }

    if app.loading {
        lines.push(Line::from(Span::styled(
            "  ⠋ thinking...",
            Style::default().fg(Color::DarkGray).add_modifier(Modifier::DIM),
        )));
    }

    // Auto-scroll: show last N lines that fit
    let visible = inner_area.height as usize;
    let skip = if lines.len() > visible + app.scroll_offset as usize {
        lines.len() - visible - app.scroll_offset as usize
    } else {
        0
    };

    let visible_lines: Vec<Line> = lines.into_iter().skip(skip).take(visible).collect();
    f.render_widget(
        Paragraph::new(visible_lines).wrap(Wrap { trim: false }),
        inner_area,
    );
}

fn draw_input(f: &mut Frame, app: &App, area: Rect) {
    let color = mode_color(&app.mode);
    let block = Block::default()
        .borders(Borders::ALL)
        .border_style(Style::default().fg(color))
        .title(Span::styled(
            format!(" {} ", app.mode.label()),
            Style::default().fg(color).add_modifier(Modifier::BOLD),
        ));

    let input = Paragraph::new(app.input.as_str())
        .block(block)
        .style(Style::default().fg(Color::White));

    f.render_widget(input, area);

    // Cursor
    f.set_cursor_position((
        area.x + app.cursor_pos as u16 + 1,
        area.y + 1,
    ));
}

fn draw_status_bar(f: &mut Frame, app: &App, area: Rect) {
    let mode_hint = format!(
        " Tab:mode  /help  │  {}  │  tools:{}",
        app.model.split('/').last().unwrap_or(&app.model),
        if app.mode.tools_enabled() { "on" } else { "off" }
    );

    let status_text = if app.status.is_empty() {
        mode_hint
    } else {
        format!("{} │ {}", app.status, mode_hint)
    };

    let bar = Paragraph::new(Line::from(Span::styled(
        status_text,
        Style::default().fg(Color::DarkGray),
    )));
    f.render_widget(bar, area);
}

fn draw_model_picker(f: &mut Frame, app: &App) {
    let area = f.area();
    let w = 60.min(area.width.saturating_sub(4));
    let h = 20.min(area.height.saturating_sub(4));
    let popup = Rect::new(
        (area.width - w) / 2,
        (area.height - h) / 2,
        w,
        h,
    );

    f.render_widget(Clear, popup);

    let items: Vec<ListItem> = app
        .models
        .iter()
        .enumerate()
        .map(|(i, m)| {
            let style = if i == app.model_picker_index {
                Style::default().fg(Color::Black).bg(Color::Cyan).add_modifier(Modifier::BOLD)
            } else if *m == app.model {
                Style::default().fg(Color::Cyan)
            } else {
                Style::default().fg(Color::White)
            };
            ListItem::new(Span::styled(format!(" {m}"), style))
        })
        .collect();

    let list = List::new(items).block(
        Block::default()
            .title(" Models (↑↓ Enter Esc) ")
            .borders(Borders::ALL)
            .border_style(Style::default().fg(Color::Cyan)),
    );

    f.render_widget(list, popup);
}

fn wrap_text(text: &str, width: usize) -> Vec<String> {
    if width == 0 {
        return vec![text.to_string()];
    }
    let mut lines = Vec::new();
    let mut current = String::new();
    for word in text.split_whitespace() {
        if current.is_empty() {
            current = word.to_string();
        } else if current.len() + 1 + word.len() > width {
            lines.push(current);
            current = word.to_string();
        } else {
            current.push(' ');
            current.push_str(word);
        }
    }
    if !current.is_empty() {
        lines.push(current);
    }
    if lines.is_empty() {
        lines.push(String::new());
    }
    lines
}
