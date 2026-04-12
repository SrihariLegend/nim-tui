use crate::nim::{Message, NimClient, ToolCall};
use std::process::Command;

#[derive(Clone, Copy, PartialEq)]
pub enum Mode {
    Chat,
    Plan,
    Build,
}

impl Mode {
    pub fn label(&self) -> &str {
        match self {
            Mode::Chat => "Chat",
            Mode::Plan => "Plan",
            Mode::Build => "Build",
        }
    }

    pub fn tools_enabled(&self) -> bool {
        matches!(self, Mode::Build)
    }

    pub fn system_prompt(&self) -> &str {
        match self {
            Mode::Chat => "You are a helpful assistant. Answer concisely.",
            Mode::Plan => "You are a planning assistant. Break down tasks into clear steps. Do NOT execute anything, only plan.",
            Mode::Build => "You are an agentic coding assistant with tool access. Use tools to read, write files and run commands to accomplish tasks.",
        }
    }

    pub fn cycle(&self) -> Self {
        match self {
            Mode::Chat => Mode::Plan,
            Mode::Plan => Mode::Build,
            Mode::Build => Mode::Chat,
        }
    }
}

#[derive(Clone)]
pub struct ChatEntry {
    pub role: String,
    pub content: String,
}

pub struct App {
    pub client: NimClient,
    pub mode: Mode,
    pub input: String,
    pub cursor_pos: usize,
    pub messages: Vec<ChatEntry>,
    pub model: String,
    pub models: Vec<String>,
    pub model_picker_open: bool,
    pub model_picker_index: usize,
    pub loading: bool,
    pub status: String,
    pub scroll_offset: u16,
    pub should_quit: bool,
}

impl App {
    pub fn new(api_key: String) -> Self {
        Self {
            client: NimClient::new(api_key),
            mode: Mode::Chat,
            input: String::new(),
            cursor_pos: 0,
            messages: vec![ChatEntry {
                role: "system".into(),
                content: "Welcome to nim-tui! Type /help for commands. Tab to switch modes.".into(),
            }],
            model: "meta/llama-3.1-8b-instruct".into(),
            models: Vec::new(),
            model_picker_open: false,
            model_picker_index: 0,
            loading: false,
            status: String::new(),
            scroll_offset: 0,
            should_quit: false,
        }
    }

    pub fn push_msg(&mut self, role: &str, content: &str) {
        self.messages.push(ChatEntry {
            role: role.into(),
            content: content.into(),
        });
        self.scroll_offset = 0;
    }

    pub fn conversation_messages(&self) -> Vec<Message> {
        let mut msgs = vec![Message {
            role: "system".into(),
            content: self.mode.system_prompt().into(),
        }];
        for e in &self.messages {
            if e.role == "user" || e.role == "assistant" {
                msgs.push(Message {
                    role: e.role.clone(),
                    content: e.content.clone(),
                });
            }
        }
        msgs
    }

    pub fn clear_context(&mut self) {
        self.messages.clear();
        self.push_msg("system", "Context cleared.");
    }

    pub async fn send_message(&mut self) {
        let input = self.input.trim().to_string();
        if input.is_empty() {
            return;
        }
        self.input.clear();
        self.cursor_pos = 0;
        self.push_msg("user", &input);
        self.loading = true;
        self.status = "Thinking...".into();

        let msgs = self.conversation_messages();
        let tools = self.mode.tools_enabled();

        match self.client.chat(&self.model, &msgs, tools).await {
            Ok((content, tool_calls)) => {
                if !content.is_empty() {
                    self.push_msg("assistant", &content);
                }
                if !tool_calls.is_empty() {
                    self.handle_tool_calls(tool_calls).await;
                }
                self.status.clear();
            }
            Err(e) => {
                self.push_msg("error", &format!("Error: {e}"));
                self.status.clear();
            }
        }
        self.loading = false;
    }

    async fn handle_tool_calls(&mut self, tool_calls: Vec<ToolCall>) {
        for tc in tool_calls {
            let name = &tc.function.name;
            let args: serde_json::Value =
                serde_json::from_str(&tc.function.arguments).unwrap_or_default();

            self.push_msg("tool", &format!("⚡ {name}({args})"));

            let result = match name.as_str() {
                "read_file" => {
                    let path = args["path"].as_str().unwrap_or("");
                    std::fs::read_to_string(path)
                        .unwrap_or_else(|e| format!("Error reading {path}: {e}"))
                }
                "write_file" => {
                    let path = args["path"].as_str().unwrap_or("");
                    let content = args["content"].as_str().unwrap_or("");
                    if let Some(parent) = std::path::Path::new(path).parent() {
                        let _ = std::fs::create_dir_all(parent);
                    }
                    match std::fs::write(path, content) {
                        Ok(_) => format!("Wrote {path}"),
                        Err(e) => format!("Error writing {path}: {e}"),
                    }
                }
                "run_command" => {
                    let cmd = args["command"].as_str().unwrap_or("");
                    match Command::new("sh").arg("-c").arg(cmd).output() {
                        Ok(out) => {
                            let stdout = String::from_utf8_lossy(&out.stdout);
                            let stderr = String::from_utf8_lossy(&out.stderr);
                            format!("{stdout}{stderr}")
                        }
                        Err(e) => format!("Error: {e}"),
                    }
                }
                "list_directory" => {
                    let path = args["path"].as_str().unwrap_or(".");
                    match std::fs::read_dir(path) {
                        Ok(entries) => entries
                            .filter_map(|e| e.ok())
                            .map(|e| e.file_name().to_string_lossy().to_string())
                            .collect::<Vec<_>>()
                            .join("\n"),
                        Err(e) => format!("Error: {e}"),
                    }
                }
                _ => format!("Unknown tool: {name}"),
            };

            self.push_msg("tool_result", &result);

            // Feed result back to model for continuation
            let mut msgs = self.conversation_messages();
            msgs.push(Message {
                role: "user".into(),
                content: format!("Tool `{name}` returned:\n{result}"),
            });

            self.status = "Processing tool result...".into();
            match self.client.chat(&self.model, &msgs, true).await {
                Ok((content, _)) => {
                    if !content.is_empty() {
                        self.push_msg("assistant", &content);
                    }
                }
                Err(e) => self.push_msg("error", &format!("Error: {e}")),
            }
        }
    }

    pub async fn fetch_models(&mut self) {
        self.status = "Fetching models...".into();
        match self.client.list_models().await {
            Ok(models) => {
                self.models = models;
                self.status = format!("{} models loaded", self.models.len());
            }
            Err(e) => {
                self.status = format!("Failed to fetch models: {e}");
            }
        }
    }
}
