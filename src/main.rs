mod app;
mod commands;
mod nim;
mod ui;

use app::App;
use commands::{handle_command, CmdResult};
use crossterm::{
    event::{self, Event, KeyCode, KeyModifiers},
    execute,
    terminal::{disable_raw_mode, enable_raw_mode, EnterAlternateScreen, LeaveAlternateScreen},
};
use ratatui::{backend::CrosstermBackend, Terminal};
use std::{env, io};

#[tokio::main]
async fn main() -> Result<(), Box<dyn std::error::Error>> {
    let api_key = env::var("NVIDIA_API_KEY").unwrap_or_else(|_| {
        eprintln!("Set NVIDIA_API_KEY environment variable");
        std::process::exit(1);
    });

    enable_raw_mode()?;
    let mut stdout = io::stdout();
    execute!(stdout, EnterAlternateScreen)?;
    let backend = CrosstermBackend::new(stdout);
    let mut terminal = Terminal::new(backend)?;

    let mut app = App::new(api_key);

    loop {
        terminal.draw(|f| ui::draw(f, &app))?;

        if !event::poll(std::time::Duration::from_millis(50))? {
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
                continue;
            }

            match key.code {
                KeyCode::Char('c') if key.modifiers.contains(KeyModifiers::CONTROL) => break,
                KeyCode::Esc => app.should_quit = true,
                KeyCode::Tab => {
                    app.mode = app.mode.cycle();
                    app.status = format!("{} mode", app.mode.label());
                }
                KeyCode::Enter => {
                    if app.input.starts_with('/') {
                        if let CmdResult::Handled = handle_command(&mut app).await {}
                    } else {
                        app.send_message().await;
                    }
                }
                KeyCode::Char(c) => {
                    app.input.insert(app.cursor_pos, c);
                    app.cursor_pos += 1;
                }
                KeyCode::Backspace => {
                    if app.cursor_pos > 0 {
                        app.cursor_pos -= 1;
                        app.input.remove(app.cursor_pos);
                    }
                }
                KeyCode::Left => {
                    app.cursor_pos = app.cursor_pos.saturating_sub(1);
                }
                KeyCode::Right => {
                    if app.cursor_pos < app.input.len() {
                        app.cursor_pos += 1;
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
    Ok(())
}
