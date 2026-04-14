use crate::app::{App, Mode};
use ratatui::{
    layout::{Constraint, Direction, Layout, Rect},
    style::{Color, Modifier, Style},
    text::{Line, Span},
    widgets::{Block, Borders, Clear, List, ListItem, Paragraph, Wrap},
    Frame,
};

// Muted palette — no neon, no bright colors
const TEXT: Color = Color::Rgb(160, 160, 170);
const DIM: Color = Color::Rgb(90, 90, 105);
const FAINT: Color = Color::Rgb(55, 55, 70);
const BRIGHT: Color = Color::Rgb(210, 210, 220);
const PURPLE: Color = Color::Rgb(160, 120, 210);
const GREEN: Color = Color::Rgb(100, 185, 110);
const YELLOW: Color = Color::Rgb(200, 180, 90);
const RED: Color = Color::Rgb(195, 100, 100);

fn mode_accent(mode: &Mode) -> Color {
    match mode {
        Mode::Chat => PURPLE,
        Mode::Plan => YELLOW,
        Mode::Build => GREEN,
    }
}

pub fn draw(f: &mut Frame, app: &App) {
    let chunks = Layout::default()
        .direction(Direction::Vertical)
        .constraints([
            Constraint::Length(1), // header
            Constraint::Length(1), // blank
            Constraint::Min(1),   // chat
            Constraint::Length(1), // input
            Constraint::Length(1), // status
        ])
        .split(f.area());

    draw_header(f, app, chunks[0]);
    // chunks[1] is intentional blank line — breathing room
    draw_chat(f, app, chunks[2]);
    draw_input(f, app, chunks[3]);
    draw_status(f, app, chunks[4]);

    if app.model_picker_open {
        draw_model_picker(f, app);
    }
}

fn draw_header(f: &mut Frame, app: &App, area: Rect) {
    let short_model = app.model.split('/').last().unwrap_or(&app.model);
    let line = Line::from(vec![
        Span::styled(" nim-tui", Style::default().fg(TEXT)),
        Span::styled(" · ", Style::default().fg(FAINT)),
        Span::styled(app.mode.label(), Style::default().fg(mode_accent(&app.mode))),
        Span::styled(" · ", Style::default().fg(FAINT)),
        Span::styled(short_model, Style::default().fg(DIM)),
    ]);
    f.render_widget(Paragraph::new(line), area);
}

fn draw_chat(f: &mut Frame, app: &App, area: Rect) {
    let inner = Rect::new(area.x + 1, area.y, area.width.saturating_sub(2), area.height);
    let max_w = inner.width as usize;
    let mut lines: Vec<Line> = Vec::new();

    for entry in &app.messages {
        let (prefix, cont_prefix, style) = match entry.role.as_str() {
            "user" => (
                "❯ ",
                "  ",
                Style::default().fg(BRIGHT),
            ),
            "assistant" => (
                "  ",
                "  ",
                Style::default().fg(TEXT),
            ),
            "system" => (
                "→ ",
                "  ",
                Style::default().fg(DIM),
            ),
            "tool" => (
                "→ ",
                "  ",
                Style::default().fg(PURPLE),
            ),
            "tool_result" => (
                "  ",
                "  ",
                Style::default().fg(DIM),
            ),
            "error" => (
                "✗ ",
                "  ",
                Style::default().fg(RED),
            ),
            _ => (
                "  ",
                "  ",
                Style::default().fg(DIM),
            ),
        };

        for (i, text_line) in entry.content.lines().enumerate() {
            let p = if i == 0 { prefix } else { cont_prefix };
            let full = format!("{p}{text_line}");
            wrap_line(&full, cont_prefix, max_w, style, &mut lines);
        }
        lines.push(Line::raw("")); // breathing room
    }

    if app.loading {
        lines.push(Line::from(Span::styled("  Thinking...", Style::default().fg(DIM))));
    }

    if let Some(pending) = &app.pending_tool_confirmation {
        let name = &pending.tool_call.function.name;
        lines.push(Line::from(vec![
            Span::styled(format!("→ {name}"), Style::default().fg(YELLOW)),
            Span::styled("  y", Style::default().fg(GREEN).add_modifier(Modifier::BOLD)),
            Span::styled("/", Style::default().fg(DIM)),
            Span::styled("n", Style::default().fg(RED).add_modifier(Modifier::BOLD)),
        ]));
    }

    let visible = inner.height as usize;
    let skip = lines.len().saturating_sub(visible).saturating_sub(app.scroll_offset);
    let visible_lines: Vec<Line> = lines.into_iter().skip(skip).take(visible).collect();

    f.render_widget(
        Paragraph::new(visible_lines).wrap(Wrap { trim: false }),
        inner,
    );
}

fn wrap_line<'a>(text: &str, indent: &str, max_w: usize, style: Style, out: &mut Vec<Line<'a>>) {
    if max_w == 0 || text.len() <= max_w {
        out.push(Line::from(Span::styled(text.to_string(), style)));
        return;
    }
    let mut remaining = text;
    let mut first = true;
    while !remaining.is_empty() {
        let w = if first { max_w } else { max_w };
        first = false;
        let prefix = if !first && !remaining.starts_with(indent) {
            indent
        } else {
            ""
        };
        let effective = w.saturating_sub(prefix.len());
        let cut = if remaining.len() <= effective {
            remaining.len()
        } else {
            remaining[..effective].rfind(' ').map(|p| p + 1).unwrap_or(effective)
        };
        let (chunk, rest) = remaining.split_at(cut);
        out.push(Line::from(Span::styled(format!("{prefix}{chunk}"), style)));
        remaining = rest.trim_start();
    }
}

fn draw_input(f: &mut Frame, app: &App, area: Rect) {
    let accent = mode_accent(&app.mode);
    let line = Line::from(vec![
        Span::styled(" ❯ ", Style::default().fg(accent)),
        Span::styled(&app.input, Style::default().fg(BRIGHT)),
    ]);
    f.render_widget(Paragraph::new(line), area);

    let input_chars = app.input[..app.cursor_pos].chars().count();
    f.set_cursor_position((area.x + 3 + input_chars as u16, area.y));
}

fn draw_status(f: &mut Frame, app: &App, area: Rect) {
    let tools = if app.mode.tools_enabled() { "on" } else { "off" };
    let mut spans = vec![
        Span::styled(" Tab", Style::default().fg(DIM)),
        Span::styled(" mode", Style::default().fg(FAINT)),
        Span::styled(" · ", Style::default().fg(FAINT)),
        Span::styled("/help", Style::default().fg(DIM)),
        Span::styled(" · ", Style::default().fg(FAINT)),
        Span::styled(format!("tools:{tools}"), Style::default().fg(
            if app.mode.tools_enabled() { GREEN } else { FAINT }
        )),
    ];
    if !app.status.is_empty() {
        spans.push(Span::styled(" · ", Style::default().fg(FAINT)));
        spans.push(Span::styled(&app.status, Style::default().fg(PURPLE)));
    }
    f.render_widget(Paragraph::new(Line::from(spans)), area);
}

fn draw_model_picker(f: &mut Frame, app: &App) {
    if app.models.is_empty() { return; }
    let area = f.area();
    let w = 56.min(area.width.saturating_sub(4));
    let h = 18.min(area.height.saturating_sub(4));
    let popup = Rect::new((area.width - w) / 2, (area.height - h) / 2, w, h);

    f.render_widget(Clear, popup);

    let items: Vec<ListItem> = app.models.iter().enumerate().map(|(i, m)| {
        let style = if i == app.model_picker_index {
            Style::default().fg(Color::Black).bg(PURPLE)
        } else if *m == app.model {
            Style::default().fg(PURPLE)
        } else {
            Style::default().fg(TEXT)
        };
        ListItem::new(Span::styled(format!(" {m}"), style))
    }).collect();

    let list = List::new(items).block(
        Block::default()
            .title(Span::styled(" Models ", Style::default().fg(TEXT)))
            .borders(Borders::ALL)
            .border_style(Style::default().fg(FAINT)),
    );

    let mut state = ratatui::widgets::ListState::default();
    state.select(Some(app.model_picker_index));
    f.render_stateful_widget(list, popup, &mut state);
}
