use crate::app::{App, Mode};

pub enum CmdResult {
    Handled,
    NotACommand,
}

pub async fn handle_command(app: &mut App) -> CmdResult {
    let input = app.input.trim().to_string();
    if !input.starts_with('/') {
        return CmdResult::NotACommand;
    }

    let parts: Vec<&str> = input.splitn(2, ' ').collect();
    let cmd = parts[0];
    let _arg = parts.get(1).unwrap_or(&"");

    app.input.clear();
    app.cursor_pos = 0;

    match cmd {
        "/help" => {
            app.push_msg(
                "system",
                "/help       - Show this help\n\
                 /clear      - Clear conversation\n\
                 /models     - List & pick a model\n\
                 /model      - Show current model\n\
                 /mode       - Cycle mode (Chat→Plan→Build)\n\
                 /quit       - Exit\n\
                 Tab         - Cycle mode\n\
                 Esc         - Close picker / cancel",
            );
        }
        "/clear" => app.clear_context(),
        "/models" => {
            if app.models.is_empty() {
                app.fetch_models().await;
            }
            if !app.models.is_empty() {
                app.model_picker_open = true;
                app.model_picker_index = app
                    .models
                    .iter()
                    .position(|m| m == &app.model)
                    .unwrap_or(0);
            }
        }
        "/model" => {
            app.push_msg("system", &format!("Current model: {}", app.model));
        }
        "/mode" => {
            app.mode = app.mode.cycle();
            app.push_msg(
                "system",
                &format!(
                    "Switched to {} mode{}",
                    app.mode.label(),
                    if app.mode == Mode::Build {
                        " (tools enabled)"
                    } else {
                        ""
                    }
                ),
            );
        }
        "/quit" => app.should_quit = true,
        _ => {
            app.push_msg("error", &format!("Unknown command: {cmd}. Type /help"));
        }
    }

    CmdResult::Handled
}
