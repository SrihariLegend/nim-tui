mod app;
mod channels;
mod commands;
mod config;
mod nim;
mod ui;

use app::App;
use commands::{handle_command, NOT_A_COMMAND};
use crossterm::{
    event::{self, Event, KeyCode, KeyModifiers},
    execute,
    terminal::{disable_raw_mode, enable_raw_mode, EnterAlternateScreen, LeaveAlternateScreen},
};
use ratatui::{backend::CrosstermBackend, Terminal};
use std::{env, io};
use tracing_subscriber::EnvFilter;
use tracing::info;

#[tokio::main]
async fn main() -> Result<(), Box<dyn std::error::Error>> {
    let file_appender = tracing_appender::rolling::daily(".", "nim-tui.log");
    let (non_blocking, _guard) = tracing_appender::non_blocking(file_appender);
    tracing_subscriber::fmt()
        .with_env_filter(EnvFilter::from_default_env().add_directive(tracing::Level::INFO.into()))
        .with_writer(non_blocking)
        .with_ansi(false)
        .init();
    let _ = dotenvy::dotenv(); // load .env if present; ignore error if absent
    let cfg = config::load();
    let api_key = env::var("NVIDIA_API_KEY")
        .ok()
        .or(cfg.api_key)
        .unwrap_or_else(|| {
            eprintln!("Set NVIDIA_API_KEY env var or add api_key to ~/.config/nim-tui/config.toml");
            std::process::exit(1);
        });

    enable_raw_mode()?;
    let mut stdout = io::stdout();
    execute!(stdout, EnterAlternateScreen)?;
    let backend = CrosstermBackend::new(stdout);
    let mut terminal = Terminal::new(backend)?;

    let mut app = App::new(api_key);
    if let Some(model) = cfg.default_model {
        app.model = model;
    }

    loop {
        terminal.draw(|f| ui::draw(f, &app))?;

        app.try_receive_api_result();
        app.dispatch_pending_tool_calls().await;

        if !event::poll(std::time::Duration::from_millis(50))? {
            continue;
        }

        // Pending tool confirmation intercept
        if app.pending_tool_confirmation.is_some() {
            if let Event::Key(key) = event::read()? {
                match key.code {
                    KeyCode::Char('y') | KeyCode::Char('Y') => { app.confirm_pending_tool().await; }
                    KeyCode::Char('n') | KeyCode::Char('N') => { app.skip_pending_tool().await; }
                    _ => { app.push_msg("system", "Press y to confirm or n to skip"); }
                }
            }
            continue;
        }

        if let Event::Key(key) = event::read()? {
            // Model picker mode
            if app.model_picker_open {
                match key.code {
                    KeyCode::Esc => app.model_picker_open = false,
                    KeyCode::Up => {
                        if app.model_picker_index > 0 {
                            app.model_picker_index -= 1;
                        }
                    }
                    KeyCode::Down => {
                        if app.model_picker_index + 1 < app.models.len() {
                            app.model_picker_index += 1;
                        }
                    }
                    KeyCode::Enter => {
                        if let Some(m) = app.models.get(app.model_picker_index) {
                            app.model = m.clone();
                            app.push_msg("system", &format!("Model set to {}", app.model));
                        }
                        app.model_picker_open = false;
                    }
                    _ => {}
                }
                continue;
            }

            // Normal mode
            if app.loading {
                match key.code {
                    KeyCode::Char('c') if key.modifiers.contains(KeyModifiers::CONTROL) => break,
                    KeyCode::Esc => { app.cancel_current_request(); }
                    _ => continue,
                }
                continue;
            }

            match key.code {
                KeyCode::Char('c') if key.modifiers.contains(KeyModifiers::CONTROL) => break,
                KeyCode::Esc => app.should_quit = true,
                KeyCode::Tab => {
                    let old_label = app.mode.label().to_string();
                    app.mode = app.mode.cycle();
                    app.invalidate_conversation_cache();
                    info!(from = %old_label, to = %app.mode.label(), "mode transition");
                    app.status = format!("{} mode", app.mode.label());
                    if matches!(app.mode, app::Mode::Build) {
                        app.push_msg("system", "⚠ Build mode: the AI can read/write files and run commands on your system.");
                    }
                }
                KeyCode::Enter => {
                    if key.modifiers.contains(KeyModifiers::SHIFT) {
                        if app.input.chars().count() < 4096 {
                            app.input.insert(app.cursor_pos, '\n');
                            app.cursor_pos += 1;
                        }
                    } else if app.input.starts_with('/') {
                        if handle_command(&mut app).await == NOT_A_COMMAND {
                            app.send_message().await;
                        }
                    } else {
                        app.send_message().await;
                    }
                }
                KeyCode::Char(c) => {
                    if app.input.chars().count() < 4096 {
                        app.input.insert(app.cursor_pos, c);
                        app.cursor_pos += c.len_utf8();
                    }
                }
                KeyCode::Backspace => {
                    if app.cursor_pos > 0 {
                        let prev = app.input[..app.cursor_pos]
                            .char_indices()
                            .next_back()
                            .map(|(i, _)| i)
                            .unwrap_or(0);
                        app.input.remove(prev);
                        app.cursor_pos = prev;
                    }
                }
                KeyCode::Left => {
                    if app.cursor_pos > 0 {
                        app.cursor_pos = app.input[..app.cursor_pos]
                            .char_indices()
                            .next_back()
                            .map(|(i, _)| i)
                            .unwrap_or(0);
                    }
                }
                KeyCode::Right => {
                    if app.cursor_pos < app.input.len() {
                        let ch = app.input[app.cursor_pos..].chars().next().unwrap();
                        app.cursor_pos += ch.len_utf8();
                    }
                }
                KeyCode::Up => {
                    app.scroll_offset = app.scroll_offset.saturating_add(3);
                }
                KeyCode::Down => {
                    app.scroll_offset = app.scroll_offset.saturating_sub(3);
                }
                _ => {}
            }
        }

        if app.should_quit {
            break;
        }
    }

    disable_raw_mode()?;
    execute!(terminal.backend_mut(), LeaveAlternateScreen)?;
    info!("application exit");
    Ok(())
}
