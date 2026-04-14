use crate::app::{App, Mode};
use tracing::{info, warn};

/// `true` = input was not a known command and should be passed through to the AI.
/// `false` = command was handled.
pub type CmdResult = bool;
pub const NOT_A_COMMAND: CmdResult = true;
pub const HANDLED: CmdResult = false;

pub async fn handle_command(app: &mut App) -> CmdResult {
    let input = app.input.trim().to_string();
    if !input.starts_with('/') {
        return NOT_A_COMMAND;
    }

    let parts: Vec<&str> = input.splitn(2, ' ').collect();
    let cmd = parts[0];
    let _arg = parts.get(1).unwrap_or(&"");

    app.input.clear();
    app.cursor_pos = 0;

    match cmd {
        "/help" => {
            info!(command = %cmd, "command executed");
            app.push_msg(
                "system",
                "/help       - Show this help\n\
                 /clear      - Clear conversation\n\
                 /models     - List & pick a model\n\
                 /model      - Show current model\n\
                 /mode       - Cycle mode (Chat→Plan→Build)\n\
                 /save       - Save session to disk\n\
                 /load       - Load session from disk\n\
                 /quit       - Exit\n\
                 Tab         - Cycle mode\n\
                 Esc         - Close picker / cancel",
            );
        }
        "/clear" => { info!(command = %cmd, "command executed"); app.clear_context() },
        "/models" => {
            info!(command = %cmd, "command executed");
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
            info!(command = %cmd, "command executed");
            app.push_msg("system", &format!("Current model: {}", app.model));
        }
        "/mode" => {
            info!(command = %cmd, "command executed");
            app.mode = app.mode.cycle();
            app.invalidate_conversation_cache();
            let label = app.mode.label();
            if app.mode == Mode::Build {
                app.push_msg("system", &format!("Switched to {label} mode (tools enabled)\n⚠ Build mode: the AI can read/write files and run commands on your system."));
            } else {
                app.push_msg("system", &format!("Switched to {label} mode"));
            }
        }
        "/quit" => { info!(command = %cmd, "command executed"); app.should_quit = true },
        "/save" => { info!(command = %cmd, "command executed"); app.save_session().await },
        "/load" => { info!(command = %cmd, "command executed"); app.load_session().await },
        _ => {
            warn!(command = %cmd, "unknown command attempted");
            // Unknown command: restore input and pass through to AI as a regular message
            app.input = input.clone();
            app.cursor_pos = app.input.len();
            return NOT_A_COMMAND;
        }
    }

    HANDLED
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::app::{App, Mode};

    fn make_app() -> App { App::new("test-key".into()) }

    #[tokio::test]
    async fn test_help_command() {
        let mut app = make_app();
        app.input = "/help".into();
        handle_command(&mut app).await;
        assert!(app.messages.iter().any(|m| m.content.contains("/help")));
    }

    #[tokio::test]
    async fn test_clear_command() {
        let mut app = make_app();
        app.push_msg("user", "hi");
        app.input = "/clear".into();
        handle_command(&mut app).await;
        assert!(app.messages.iter().all(|m| m.role != "user"));
    }

    #[tokio::test]
    async fn test_model_command() {
        let mut app = make_app();
        let model = app.model.clone();
        app.input = "/model".into();
        handle_command(&mut app).await;
        assert!(app.messages.iter().any(|m| m.content.contains(&model)));
    }

    #[tokio::test]
    async fn test_mode_command_cycles() {
        let mut app = make_app();
        assert!(matches!(app.mode, Mode::Chat));
        app.input = "/mode".into();
        handle_command(&mut app).await;
        assert!(matches!(app.mode, Mode::Plan));
    }

    #[tokio::test]
    async fn test_quit_command() {
        let mut app = make_app();
        app.input = "/quit".into();
        handle_command(&mut app).await;
        assert!(app.should_quit);
    }

    #[tokio::test]
    async fn test_unknown_command_returns_not_a_command() {
        let mut app = make_app();
        app.input = "/unknown".into();
        let result = handle_command(&mut app).await;
        assert_eq!(result, NOT_A_COMMAND);
    }

    #[tokio::test]
    async fn test_non_slash_input_returns_not_a_command() {
        let mut app = make_app();
        app.input = "hello".into();
        let result = handle_command(&mut app).await;
        assert_eq!(result, NOT_A_COMMAND);
    }
}
