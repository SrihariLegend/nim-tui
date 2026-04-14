use crate::app::{App, Mode};
use ratatui::{
    layout::{Constraint, Direction, Layout, Rect},
    style::{Color, Modifier, Style},
    text::{Line, Span},
    widgets::{Block, Borders, Clear, List, ListItem, Paragraph, Wrap},
    Frame,
};

const SPINNER: &[char] = &['⠋', '⠙', '⠹', '⠸', '⠼', '⠴', '⠦', '⠧', '⠇', '⠏'];

fn mode_color(mode: &Mode) -> Color {
    match mode {
        Mode::Chat => Color::Cyan,
        Mode::Plan => Color::Yellow,
        Mode::Build => Color::Green,
    }
}

fn spinner_char() -> char {
    let ms = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .unwrap_or_default()
        .as_millis();
    SPINNER[(ms / 80) as usize % SPINNER.len()]
}

pub fn draw(f: &mut Frame, app: &App) {
    let area = f.area();

    // Fill entire background with dark base
    f.render_widget(
        Block::default().style(Style::default().bg(Color::Rgb(18, 18, 24))),
        area,
    );

    let chunks = Layout::default()
        .direction(Direction::Vertical)
        .constraints([
            Constraint::Length(1), // top bar
            Constraint::Length(1), // separator
            Constraint::Min(1),   // chat
            Constraint::Length(1), // input separator
            Constraint::Length(1), // input
            Constraint::Length(1), // status bar
        ])
        .split(area);

    draw_top_bar(f, app, chunks[0]);
    draw_separator(f, chunks[1], Color::Rgb(40, 40, 50));
    draw_chat(f, app, chunks[2]);
    draw_separator(f, chunks[3], Color::Rgb(40, 40, 50));
    draw_input(f, app, chunks[4]);
    draw_status_bar(f, app, chunks[5]);

    if app.model_picker_open {
        draw_model_picker(f, app);
    }
}

fn draw_separator(f: &mut Frame, area: Rect, color: Color) {
    let line = "─".repeat(area.width as usize);
    f.render_widget(
        Paragraph::new(Line::from(Span::styled(
            line,
            Style::default().fg(color),
        )))
        .style(Style::default().bg(Color::Rgb(18, 18, 24))),
        area,
    );
}

fn draw_top_bar(f: &mut Frame, app: &App, area: Rect) {
    let color = mode_color(&app.mode);
    let tools_indicator = if app.mode.tools_enabled() { " ⚡" } else { "" };

    let line = Line::from(vec![
        Span::styled(
            " nim-tui ",
            Style::default()
                .fg(Color::Rgb(18, 18, 24))
                .bg(Color::Cyan)
                .add_modifier(Modifier::BOLD),
        ),
        Span::styled("  ", Style::default().bg(Color::Rgb(18, 18, 24))),
        Span::styled(
            format!(" {} ", app.mode.label()),
            Style::default()
                .fg(Color::Rgb(18, 18, 24))
                .bg(color)
                .add_modifier(Modifier::BOLD),
        ),
        Span::styled(
            tools_indicator,
            Style::default()
                .fg(color)
                .bg(Color::Rgb(18, 18, 24)),
        ),
        Span::styled(
            "  │  ",
            Style::default()
                .fg(Color::Rgb(60, 60, 75))
                .bg(Color::Rgb(18, 18, 24)),
        ),
        Span::styled(
            &app.model,
            Style::default()
                .fg(Color::Rgb(100, 100, 120))
                .bg(Color::Rgb(18, 18, 24)),
        ),
    ]);

    f.render_widget(
        Paragraph::new(line).style(Style::default().bg(Color::Rgb(18, 18, 24))),
        area,
    );
}

fn draw_chat(f: &mut Frame, app: &App, area: Rect) {
    // Inset 1 col on each side for breathing room
    let inner = Rect::new(area.x + 1, area.y, area.width.saturating_sub(2), area.height);

    let mut lines: Vec<Line> = Vec::new();
    let bg = Style::default().bg(Color::Rgb(18, 18, 24));

    for entry in &app.messages {
        let (prefix, style) = match entry.role.as_str() {
            "user" => (
                "❯ ",
                Style::default()
                    .fg(Color::Cyan)
                    .bg(Color::Rgb(18, 18, 24))
                    .add_modifier(Modifier::BOLD),
            ),
            "assistant" => (
                "  ",
                Style::default()
                    .fg(Color::Rgb(210, 210, 220))
                    .bg(Color::Rgb(18, 18, 24)),
            ),
            "system" => (
                "• ",
                Style::default()
                    .fg(Color::Rgb(80, 80, 100))
                    .bg(Color::Rgb(18, 18, 24)),
            ),
            "tool" => (
                "⚡ ",
                Style::default()
                    .fg(Color::Yellow)
                    .bg(Color::Rgb(18, 18, 24)),
            ),
            "tool_result" => (
                "  ↳ ",
                Style::default()
                    .fg(Color::Rgb(80, 80, 100))
                    .bg(Color::Rgb(18, 18, 24)),
            ),
            "error" => (
                "✗ ",
                Style::default()
                    .fg(Color::Rgb(230, 80, 80))
                    .bg(Color::Rgb(18, 18, 24)),
            ),
            _ => (
                "  ",
                bg,
            ),
        };

        let wrap_indent = " ".repeat(prefix.chars().count());
        let max_w = inner.width as usize;

        for (i, text_line) in entry.content.lines().enumerate() {
            let p = if i == 0 { prefix } else { &wrap_indent };
            let full = format!("{p}{text_line}");

            // Manual word-wrap
            if full.len() <= max_w || max_w == 0 {
                lines.push(Line::from(Span::styled(full, style)));
            } else {
                let mut remaining = full.as_str();
                let mut first = true;
                while !remaining.is_empty() {
                    let w = if first { max_w } else { max_w.saturating_sub(wrap_indent.len()) };
                    first = false;
                    let cut = if remaining.len() <= w {
                        remaining.len()
                    } else {
                        remaining[..w]
                            .rfind(' ')
                            .map(|p| p + 1)
                            .unwrap_or(w)
                    };
                    let (chunk, rest) = remaining.split_at(cut);
                    let display = if lines.last().map_or(true, |_| !first) && !chunk.starts_with(prefix) && !chunk.starts_with(&wrap_indent) {
                        format!("{wrap_indent}{chunk}")
                    } else {
                        chunk.to_string()
                    };
                    lines.push(Line::from(Span::styled(display, style)));
                    remaining = rest.trim_start();
                }
            }
        }
        lines.push(Line::styled("", bg)); // blank line between messages
    }

    // Loading spinner
    if app.loading {
        let spin = spinner_char();
        lines.push(Line::from(Span::styled(
            format!("  {spin} thinking..."),
            Style::default()
                .fg(Color::Cyan)
                .bg(Color::Rgb(18, 18, 24))
                .add_modifier(Modifier::DIM),
        )));
    }

    // Pending tool confirmation highlight
    if let Some(pending) = &app.pending_tool_confirmation {
        let name = &pending.tool_call.function.name;
        lines.push(Line::from(vec![
            Span::styled(
                format!("  ⚠ {name}"),
                Style::default()
                    .fg(Color::Yellow)
                    .bg(Color::Rgb(18, 18, 24))
                    .add_modifier(Modifier::BOLD),
            ),
            Span::styled(
                " — press ",
                Style::default()
                    .fg(Color::Rgb(100, 100, 120))
                    .bg(Color::Rgb(18, 18, 24)),
            ),
            Span::styled(
                "y",
                Style::default()
                    .fg(Color::Green)
                    .bg(Color::Rgb(18, 18, 24))
                    .add_modifier(Modifier::BOLD),
            ),
            Span::styled(
                " to confirm, ",
                Style::default()
                    .fg(Color::Rgb(100, 100, 120))
                    .bg(Color::Rgb(18, 18, 24)),
            ),
            Span::styled(
                "n",
                Style::default()
                    .fg(Color::Rgb(230, 80, 80))
                    .bg(Color::Rgb(18, 18, 24))
                    .add_modifier(Modifier::BOLD),
            ),
            Span::styled(
                " to skip",
                Style::default()
                    .fg(Color::Rgb(100, 100, 120))
                    .bg(Color::Rgb(18, 18, 24)),
            ),
        ]));
    }

    let visible = inner.height as usize;
    let skip = lines.len().saturating_sub(visible).saturating_sub(app.scroll_offset);
    let visible_lines: Vec<Line> = lines.into_iter().skip(skip).take(visible).collect();

    f.render_widget(
        Paragraph::new(visible_lines)
            .wrap(Wrap { trim: false })
            .style(Style::default().bg(Color::Rgb(18, 18, 24))),
        inner,
    );
}

fn draw_input(f: &mut Frame, app: &App, area: Rect) {
    let color = mode_color(&app.mode);

    let line = Line::from(vec![
        Span::styled(" ", Style::default().bg(Color::Rgb(18, 18, 24))),
        Span::styled(
            format!("{} ", app.mode.label()),
            Style::default()
                .fg(color)
                .bg(Color::Rgb(18, 18, 24))
                .add_modifier(Modifier::BOLD),
        ),
        Span::styled(
            "❯ ",
            Style::default()
                .fg(color)
                .bg(Color::Rgb(18, 18, 24)),
        ),
        Span::styled(
            &app.input,
            Style::default()
                .fg(Color::Rgb(220, 220, 230))
                .bg(Color::Rgb(18, 18, 24)),
        ),
    ]);

    f.render_widget(
        Paragraph::new(line).style(Style::default().bg(Color::Rgb(18, 18, 24))),
        area,
    );

    // Cursor position: " " + "Mode " + "❯ " + input chars up to cursor
    let mode_label_len = app.mode.label().len() + 1; // "Chat " etc
    let input_chars = app.input[..app.cursor_pos].chars().count();
    let cursor_x = 1 + mode_label_len + 2 + input_chars; // space + label + "❯ " + chars
    f.set_cursor_position((area.x + cursor_x as u16, area.y));
}

fn draw_status_bar(f: &mut Frame, app: &App, area: Rect) {
    let short_model = app.model.split('/').last().unwrap_or(&app.model);
    let tools = if app.mode.tools_enabled() { "on" } else { "off" };

    let mut spans = vec![
        Span::styled(
            " Tab",
            Style::default()
                .fg(Color::Rgb(140, 140, 160))
                .bg(Color::Rgb(25, 25, 35)),
        ),
        Span::styled(
            " mode  ",
            Style::default()
                .fg(Color::Rgb(80, 80, 100))
                .bg(Color::Rgb(25, 25, 35)),
        ),
        Span::styled(
            "/help",
            Style::default()
                .fg(Color::Rgb(140, 140, 160))
                .bg(Color::Rgb(25, 25, 35)),
        ),
        Span::styled(
            "  │  ",
            Style::default()
                .fg(Color::Rgb(50, 50, 65))
                .bg(Color::Rgb(25, 25, 35)),
        ),
        Span::styled(
            short_model,
            Style::default()
                .fg(Color::Rgb(100, 100, 120))
                .bg(Color::Rgb(25, 25, 35)),
        ),
        Span::styled(
            "  │  ",
            Style::default()
                .fg(Color::Rgb(50, 50, 65))
                .bg(Color::Rgb(25, 25, 35)),
        ),
        Span::styled(
            format!("tools:{tools}"),
            Style::default()
                .fg(if app.mode.tools_enabled() {
                    Color::Green
                } else {
                    Color::Rgb(80, 80, 100)
                })
                .bg(Color::Rgb(25, 25, 35)),
        ),
    ];

    if !app.status.is_empty() {
        spans.push(Span::styled(
            "  │  ",
            Style::default()
                .fg(Color::Rgb(50, 50, 65))
                .bg(Color::Rgb(25, 25, 35)),
        ));
        spans.push(Span::styled(
            &app.status,
            Style::default()
                .fg(Color::Cyan)
                .bg(Color::Rgb(25, 25, 35)),
        ));
    }

    f.render_widget(
        Paragraph::new(Line::from(spans)).style(Style::default().bg(Color::Rgb(25, 25, 35))),
        area,
    );
}

fn draw_model_picker(f: &mut Frame, app: &App) {
    if app.models.is_empty() {
        return;
    }
    let area = f.area();
    let w = 60.min(area.width.saturating_sub(4));
    let h = 20.min(area.height.saturating_sub(6));
    let popup = Rect::new((area.width - w) / 2, (area.height - h) / 2, w, h);

    // Dim overlay
    f.render_widget(Clear, popup);

    let items: Vec<ListItem> = app
        .models
        .iter()
        .enumerate()
        .map(|(i, m)| {
            let style = if i == app.model_picker_index {
                Style::default()
                    .fg(Color::Rgb(18, 18, 24))
                    .bg(Color::Cyan)
                    .add_modifier(Modifier::BOLD)
            } else if *m == app.model {
                Style::default()
                    .fg(Color::Cyan)
                    .bg(Color::Rgb(25, 25, 35))
            } else {
                Style::default()
                    .fg(Color::Rgb(180, 180, 195))
                    .bg(Color::Rgb(25, 25, 35))
            };
            ListItem::new(Span::styled(format!(" {m}"), style))
        })
        .collect();

    let list = List::new(items).block(
        Block::default()
            .title(Span::styled(
                " Models ↑↓ Enter Esc ",
                Style::default()
                    .fg(Color::Cyan)
                    .add_modifier(Modifier::BOLD),
            ))
            .borders(Borders::ALL)
            .border_style(Style::default().fg(Color::Rgb(60, 60, 75)))
            .style(Style::default().bg(Color::Rgb(25, 25, 35))),
    );

    let mut state = ratatui::widgets::ListState::default();
    state.select(Some(app.model_picker_index));
    f.render_stateful_widget(list, popup, &mut state);
}
