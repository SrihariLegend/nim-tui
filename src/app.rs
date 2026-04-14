use crate::channels::{ApiRequest, ApiResult, StreamToken};
use crate::nim::{Message, NimClient, ToolCall};
use std::process::Command;
use std::time::Duration;
use tokio::sync::mpsc;
use tracing::{error, info, info_span, warn};

const TOOL_TIMEOUT_SECS: u64 = 30;
const MAX_CONTEXT_MESSAGES: usize = 50;
const MAX_CONTEXT_TOKENS: usize = 6000;

fn estimate_tokens(text: &str) -> usize {
    text.split_whitespace().count() * 4 / 3
}
const MAX_TOOL_DEPTH: u8 = 5;

// Best-effort safety filter — NOT a security boundary
const BLOCKED_PATTERNS: &[&str] = &[
    "rm -rf /", "mkfs", "dd if=", ":(){", "chmod -R 777 /",
    "shutdown", "reboot", "halt", "init 0", "init 6",
];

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

pub struct PendingTool {
    pub(crate) tool_call: crate::nim::ToolCall,
    pub(crate) remaining_calls: Vec<crate::nim::ToolCall>,
    pub(crate) depth: u8,
}

#[derive(Clone, serde::Serialize, serde::Deserialize)]
pub struct ChatEntry {
    pub(crate) role: String,
    pub(crate) content: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub(crate) tool_call_id: Option<String>,
}

pub struct App {
    pub(crate) client: NimClient,
    pub(crate) mode: Mode,
    pub(crate) input: String,
    pub(crate) cursor_pos: usize,
    pub(crate) messages: Vec<ChatEntry>,
    pub(crate) model: String,
    pub(crate) models: Vec<String>,
    pub(crate) model_picker_open: bool,
    pub(crate) model_picker_index: usize,
    pub(crate) loading: bool,
    pub(crate) status: String,
    pub(crate) scroll_offset: usize,
    pub(crate) should_quit: bool,
    pub(crate) api_tx: mpsc::Sender<ApiRequest>,
    pub(crate) api_rx: mpsc::Receiver<ApiResult>,
    pub(crate) stream_rx: Option<mpsc::Receiver<StreamToken>>,
    pub(crate) pending_tool_confirmation: Option<PendingTool>,
    pub(crate) cancel_token: Option<tokio_util::sync::CancellationToken>,
    pub(crate) pending_tool_dispatch: Option<Vec<ToolCall>>,
    conversation_cache: Option<Vec<Message>>,
}

fn truncate_str(s: &str, max: usize) -> &str {
    s.char_indices().nth(max).map_or(s, |(i, _)| &s[..i])
}

/// Path traversal guard — prevents access outside project directory.
fn validate_path(path: &str) -> Result<std::path::PathBuf, String> {
    let cwd = std::env::current_dir().map_err(|e| e.to_string())?;
    let candidate = cwd.join(path);
    // Resolve without requiring the path to exist yet (for write_file)
    let resolved = if candidate.exists() {
        candidate.canonicalize().map_err(|e| e.to_string())?
    } else {
        // Normalize manually: reject any ParentDir components
        if std::path::Path::new(path).components().any(|c| c == std::path::Component::ParentDir)
            || std::path::Path::new(path).is_absolute()
        {
            return Err(format!("Path '{path}' is outside the working directory"));
        }
        candidate
    };
    if !resolved.starts_with(&cwd) {
        return Err(format!("Path '{path}' is outside the working directory"));
    }
    Ok(resolved)
}

pub fn validate_tool_args(name: &str, args: &serde_json::Value) -> Result<(), String> {
    let req_str = |field: &str| -> Result<(), String> {
        match args[field].as_str().filter(|s| !s.is_empty()) {
            Some(_) => Ok(()),
            None => Err(format!("{name} requires a non-empty '{field}' argument")),
        }
    };
    match name {
        "read_file" => req_str("path"),
        "write_file" => req_str("path").and(req_str("content")),
        "run_command" => req_str("command"),
        "list_directory" => Ok(()), // path defaults to "."
        _ => Ok(()),
    }
}

fn friendly_net_error(e: &str) -> String {
    if e.contains("connection") || e.contains("dns") || e.contains("network") || e.contains("timeout") {
        "Network unavailable — check your connection".into()
    } else if e.contains("401") || e.contains("403") {
        "Authentication failed — check NVIDIA_API_KEY".into()
    } else if e.contains("429") {
        "Rate limited — please wait and retry".into()
    } else if e.contains("5") && e.len() >= 3 {
        "API server error — try again later".into()
    } else {
        e.to_string()
    }
}

impl App {
    pub fn new(api_key: String) -> Self {
        let client = NimClient::new(api_key);
        let (req_tx, mut req_rx) = mpsc::channel::<ApiRequest>(1);
        let (res_tx, res_rx) = mpsc::channel::<ApiResult>(1);
        let worker_client = client.clone();
        tokio::spawn(async move {
            while let Some(req) = req_rx.recv().await {
                let result = tokio::select! {
                    r = worker_client.chat(&req.model, &req.messages, req.tools_enabled) => {
                        match r {
                            Ok((content, tool_calls)) => ApiResult { content, tool_calls, error: None },
                            Err(e) => ApiResult { content: String::new(), tool_calls: vec![], error: Some(e) },
                        }
                    }
                    _ = req.cancel.cancelled() => {
                        ApiResult { content: String::new(), tool_calls: vec![], error: Some("Request cancelled by user".into()) }
                    }
                };
                let _ = res_tx.send(result).await;
            }
        });
        Self {
            client,
            mode: Mode::Chat,
            input: String::new(),
            cursor_pos: 0,
            messages: vec![ChatEntry {
                role: "system".into(),
                content: "Welcome to nim-tui! Type /help for commands. Tab to switch modes.".into(),
                tool_call_id: None,
            }],
            model: "meta/llama-3.1-8b-instruct".into(),
            models: Vec::new(),
            model_picker_open: false,
            model_picker_index: 0,
            loading: false,
            status: String::new(),
            scroll_offset: 0,
            should_quit: false,
            api_tx: req_tx,
            api_rx: res_rx,
            stream_rx: None,
            pending_tool_confirmation: None,
            cancel_token: None,
            pending_tool_dispatch: None,
            conversation_cache: None,
        }
    }

    pub fn push_msg(&mut self, role: &str, content: &str) {
        self.messages.push(ChatEntry {
            role: role.into(),
            content: content.into(),
            tool_call_id: None,
        });
        self.conversation_cache = None;
        self.scroll_offset = 0;
    }

    pub fn push_tool_result(&mut self, content: &str, tool_call_id: Option<String>) {
        self.messages.push(ChatEntry {
            role: "tool_result".into(),
            content: content.into(),
            tool_call_id,
        });
        self.conversation_cache = None;
        self.scroll_offset = 0;
    }

    pub fn invalidate_conversation_cache(&mut self) {
        self.conversation_cache = None;
    }

    pub fn conversation_messages(&mut self) -> Vec<Message> {
        if let Some(cached) = &self.conversation_cache {
            return cached.clone();
        }
        let msgs = self.build_conversation_messages();
        self.conversation_cache = Some(msgs.clone());
        msgs
    }

    fn build_conversation_messages(&self) -> Vec<Message> {
        let mut msgs = vec![Message {
            role: "system".into(),
            content: self.mode.system_prompt().into(),
            tool_call_id: None,
        }];

        for e in &self.messages {
            if matches!(e.role.as_str(), "user" | "assistant" | "tool" | "tool_result") {
                let role = if e.role == "tool_result" { "tool" } else { &e.role };
                msgs.push(Message { role: role.into(), content: e.content.clone(), tool_call_id: e.tool_call_id.clone() });
            }
        }

        // Sliding window: keep at most MAX_CONTEXT_MESSAGES (plus system prompt)
        if msgs.len() > MAX_CONTEXT_MESSAGES + 1 {
            let system_prompt = msgs.remove(0);
            let omitted = msgs.len() - MAX_CONTEXT_MESSAGES;
            msgs = msgs.split_off(omitted);
            let trunc = Message {
                role: "system".into(),
                content: format!("[Earlier messages truncated. {omitted} messages omitted.]"),
                tool_call_id: None,
            };
            msgs.insert(0, trunc);
            msgs.insert(0, system_prompt);
        }

        // Secondary token guard: drop from front (after system prompt) until under limit
        let mut total: usize = msgs.iter().map(|m| estimate_tokens(&m.content)).sum();
        while total > MAX_CONTEXT_TOKENS && msgs.len() > 1 {
            total -= estimate_tokens(&msgs[1].content);
            msgs.remove(1);
        }

        msgs
    }

    pub fn clear_context(&mut self) {
        self.messages.clear();
        self.push_msg("system", "Context cleared.");
    }

    pub async fn send_message(&mut self) {
        let input = self.input.trim().to_string();
        if input.is_empty() { return; }
        self.input.clear();
        self.cursor_pos = 0;
        self.push_msg("user", &input);
        self.loading = true;

        let msgs = self.conversation_messages();
        let tools = self.mode.tools_enabled();

        if tools {
            // Tool-enabled: use non-streaming channel dispatch
            self.status = "Thinking...".into();
            let cancel = tokio_util::sync::CancellationToken::new();
            self.cancel_token = Some(cancel.clone());
            let req = ApiRequest { model: self.model.clone(), messages: msgs, tools_enabled: true, cancel };
            let _ = self.api_tx.send(req).await;
        } else {
            // Non-tool: use SSE streaming
            self.status = "Streaming...".into();
            let (tok_tx, tok_rx) = mpsc::channel::<StreamToken>(64);
            self.stream_rx = Some(tok_rx);
            // Create placeholder assistant message
            self.messages.push(ChatEntry { role: "assistant".into(), content: String::new(), tool_call_id: None });
            let client = self.client.clone();
            let model = self.model.clone();
            tokio::spawn(async move {
                use futures::StreamExt;
                match client.chat_stream(&model, &msgs).await {
                    Err(e) => { let _ = tok_tx.send(StreamToken::Error(e)).await; }
                    Ok(mut stream) => {
                        while let Some(item) = stream.next().await {
                            match item {
                                Ok(token) if !token.is_empty() => {
                                    if tok_tx.send(StreamToken::Token(token)).await.is_err() { break; }
                                }
                                Err(e) => { let _ = tok_tx.send(StreamToken::Error(e)).await; break; }
                                _ => {}
                            }
                        }
                        let _ = tok_tx.send(StreamToken::Done).await;
                    }
                }
            });
        }
    }

    async fn handle_tool_calls(&mut self, tool_calls: Vec<ToolCall>, depth: u8) {
        if depth >= MAX_TOOL_DEPTH {
            self.push_msg("error", "Tool call depth limit reached");
            return;
        }
        let mut calls = tool_calls.into_iter();
        while let Some(tc) = calls.next() {
            let name = tc.function.name.clone();
            let remaining: Vec<ToolCall> = calls.collect();

            // Destructive tools require confirmation
            if matches!(name.as_str(), "write_file" | "run_command") {
                let args_preview = truncate_str(&tc.function.arguments, 200).to_string();
                self.push_msg("system", &format!("⚠ Confirm {name}({args_preview})? [y/n]"));
                self.pending_tool_confirmation = Some(PendingTool {
                    tool_call: tc,
                    remaining_calls: remaining,
                    depth,
                });
                return;
            }

            // Safe tools: execute immediately
            let result = self.execute_tool(&tc, depth).await;
            self.push_tool_result(&result, tc.id.clone());
            self.feed_tool_result_to_model(result, remaining, depth).await;
            return;
        }
    }

    pub async fn confirm_pending_tool(&mut self) {
        if let Some(pending) = self.pending_tool_confirmation.take() {
            let result = self.execute_tool(&pending.tool_call, pending.depth).await;
            self.push_tool_result(&result, pending.tool_call.id.clone());
            self.feed_tool_result_to_model(result, pending.remaining_calls, pending.depth).await;
        }
    }

    pub async fn skip_pending_tool(&mut self) {
        if let Some(pending) = self.pending_tool_confirmation.take() {
            let name = &pending.tool_call.function.name;
            warn!(tool = %name, "tool skipped by user");
            self.push_msg("system", &format!("Tool {name} skipped by user"));
            if !pending.remaining_calls.is_empty() {
                self.handle_tool_calls(pending.remaining_calls, pending.depth).await;
            }
        }
    }

    async fn execute_tool(&mut self, tc: &ToolCall, _depth: u8) -> String {
        let name = &tc.function.name;
        let _span = info_span!("tool_call", name = %name).entered();
        info!(args = %truncate_str(&tc.function.arguments, 200), "tool entry");

        let args: serde_json::Value = match serde_json::from_str(&tc.function.arguments) {
            Ok(v) => v,
            Err(e) => return format!("Invalid tool arguments for {name}: {e}"),
        };

        macro_rules! req {
            ($field:expr) => {
                match args[$field].as_str().filter(|s| !s.is_empty()) {
                    Some(v) => v.to_string(),
                    None => return format!("Missing required argument '{}' for tool {name}", $field),
                }
            };
        }

        let result = match name.as_str() {
            "read_file" => {
                let path = req!("path");
                match validate_path(&path) {
                    Err(e) => { error!(tool = %name, error = %e, "path blocked"); e }
                    Ok(safe_path) => {
                        let p = safe_path.clone();
                        match tokio::time::timeout(
                            Duration::from_secs(TOOL_TIMEOUT_SECS),
                            tokio::task::spawn_blocking(move || {
                                let meta = std::fs::metadata(&p)?;
                                if meta.len() > 512 * 1024 {
                                    return Err(std::io::Error::new(std::io::ErrorKind::Other,
                                        format!("File too large ({} bytes, max 512 KiB)", meta.len())));
                                }
                                std::fs::read_to_string(&p)
                            }),
                        ).await {
                            Ok(Ok(Ok(content))) => content,
                            Ok(Ok(Err(e))) => { error!(tool=%name, error=%e, "read failed"); format!("Error reading {path}: {e}") },
                            Ok(Err(e)) => format!("Tool {name} execution failed: {e}"),
                            Err(_) => format!("Tool {name} timed out after {TOOL_TIMEOUT_SECS}s"),
                        }
                    }
                }
            }
            "write_file" => {
                let path = req!("path");
                let content = req!("content");
                match validate_path(&path) {
                    Err(e) => { error!(tool = %name, error = %e, "path blocked"); e }
                    Ok(safe_path) => {
                        let p = safe_path.clone();
                        match tokio::time::timeout(
                            Duration::from_secs(TOOL_TIMEOUT_SECS),
                            tokio::task::spawn_blocking(move || {
                                if let Some(parent) = p.parent() { let _ = std::fs::create_dir_all(parent); }
                                std::fs::write(&p, &content)
                            }),
                        ).await {
                            Ok(Ok(Ok(_))) => format!("Wrote {path}"),
                            Ok(Ok(Err(e))) => format!("Error writing {path}: {e}"),
                            Ok(Err(e)) => format!("Tool {name} execution failed: {e}"),
                            Err(_) => format!("Tool {name} timed out after {TOOL_TIMEOUT_SECS}s"),
                        }
                    }
                }
            }
            "run_command" => {
                let cmd = req!("command");
                let cmd_lower = cmd.to_lowercase();
                if cmd_lower.contains("sudo") || BLOCKED_PATTERNS.iter().any(|&p| cmd_lower.contains(p)) {
                    error!(tool = %name, cmd = %cmd, "command blocked");
                    format!("Command blocked by safety filter: {cmd}")
                } else {
                    match tokio::time::timeout(
                        Duration::from_secs(TOOL_TIMEOUT_SECS),
                        tokio::task::spawn_blocking(move || Command::new("sh").arg("-c").arg(&cmd).output()),
                    ).await {
                        Ok(Ok(Ok(out))) => {
                            let stdout = String::from_utf8_lossy(&out.stdout);
                            let stderr = String::from_utf8_lossy(&out.stderr);
                            format!("{stdout}{stderr}")
                        }
                        Ok(Ok(Err(e))) => format!("Error: {e}"),
                        Ok(Err(e)) => format!("Tool {name} execution failed: {e}"),
                        Err(_) => format!("Tool {name} timed out after {TOOL_TIMEOUT_SECS}s"),
                    }
                }
            }
            "list_directory" => {
                let path = args["path"].as_str().unwrap_or(".").to_string();
                match validate_path(&path) {
                    Err(e) => { error!(tool = %name, error = %e, "path blocked"); e }
                    Ok(safe_path) => {
                        match tokio::time::timeout(
                            Duration::from_secs(TOOL_TIMEOUT_SECS),
                            tokio::task::spawn_blocking(move || std::fs::read_dir(&safe_path)),
                        ).await {
                            Ok(Ok(Ok(entries))) => {
                                let mut names: Vec<String> = entries
                                    .filter_map(|e| e.ok())
                                    .map(|e| e.file_name().to_string_lossy().to_string())
                                    .collect();
                                names.sort();
                                names.join("\n")
                            }
                            Ok(Ok(Err(e))) => format!("Error: {e}"),
                            Ok(Err(e)) => format!("Tool {name} execution failed: {e}"),
                            Err(_) => format!("Tool {name} timed out after {TOOL_TIMEOUT_SECS}s"),
                        }
                    }
                }
            }
            _ => { error!(tool = %name, "unknown tool"); format!("Unknown tool: {name}") },
        };

        info!(result = %truncate_str(&result, 500), "tool complete");
        result
    }

    async fn feed_tool_result_to_model(&mut self, _result: String, remaining: Vec<ToolCall>, depth: u8) {
        // tool result is already in self.messages via push_msg("tool_result", ...)
        let msgs = self.conversation_messages();
        self.status = "Processing tool result...".into();
        self.loading = true;
        let cancel = tokio_util::sync::CancellationToken::new();
        self.cancel_token = Some(cancel.clone());
        let req = ApiRequest { model: self.model.clone(), messages: msgs, tools_enabled: true, cancel };
        if self.api_tx.send(req).await.is_err() {
            self.push_msg("error", "API worker unavailable");
            self.loading = false;
            self.status.clear();
        }
        // remaining calls will be merged with next API response's tool_calls
        if !remaining.is_empty() {
            let existing = self.pending_tool_dispatch.get_or_insert_with(Vec::new);
            existing.extend(remaining);
        }
        // depth tracking: store for next dispatch
        let _ = depth;
    }

    /// Drain pending_tool_dispatch and invoke handle_tool_calls.
    pub async fn dispatch_pending_tool_calls(&mut self) {
        if let Some(calls) = self.pending_tool_dispatch.take() {
            self.handle_tool_calls(calls, 0).await;
        }
    }

    pub fn cancel_current_request(&mut self) {
        self.cancel_token.take().map(|t| t.cancel());
        self.stream_rx = None;
        self.loading = false;
        self.status = "Cancelled".into();
        self.push_msg("system", "Request cancelled");
    }

    pub async fn save_session(&mut self) {
        let path = dirs::data_local_dir()
            .unwrap_or_else(|| std::path::PathBuf::from("."))
            .join("nim-tui")
            .join("session.json");
        let json = match serde_json::to_string(&self.messages) {
            Ok(j) => j,
            Err(e) => { self.push_msg("error", &format!("Serialize failed: {e}")); return; }
        };
        let n = self.messages.len();
        match tokio::task::spawn_blocking(move || {
            if let Some(parent) = path.parent() { let _ = std::fs::create_dir_all(parent); }
            std::fs::write(&path, json)
        }).await {
            Ok(Ok(_)) => self.push_msg("system", &format!("Session saved ({n} messages)")),
            Ok(Err(e)) => self.push_msg("error", &format!("Save failed: {e}")),
            Err(e) => self.push_msg("error", &format!("Save task failed: {e}")),
        }
    }

    pub async fn load_session(&mut self) {
        let path = dirs::data_local_dir()
            .unwrap_or_else(|| std::path::PathBuf::from("."))
            .join("nim-tui")
            .join("session.json");
        match tokio::task::spawn_blocking(move || {
            if !path.exists() { return Ok(None); }
            std::fs::read_to_string(&path).map(Some)
        }).await {
            Ok(Ok(None)) => self.push_msg("system", "No saved session found"),
            Ok(Ok(Some(json))) => match serde_json::from_str::<Vec<ChatEntry>>(&json) {
                Err(e) => self.push_msg("error", &format!("Corrupt session file: {e}")),
                Ok(msgs) => {
                    let n = msgs.len();
                    self.messages = msgs;
                    self.conversation_cache = None;
                    self.push_msg("system", &format!("Session loaded ({n} messages)"));
                }
            },
            Ok(Err(e)) => self.push_msg("error", &format!("Load failed: {e}")),
            Err(e) => self.push_msg("error", &format!("Load task failed: {e}")),
        }
    }

    pub fn try_receive_api_result(&mut self) {
        // Drain streaming tokens first
        if let Some(rx) = &mut self.stream_rx {
            loop {
                match rx.try_recv() {
                    Ok(StreamToken::Token(tok)) => {
                        if let Some(last) = self.messages.iter_mut().rev().find(|m| m.role == "assistant") {
                            last.content.push_str(&tok);
                            self.conversation_cache = None;
                        }
                    }
                    Ok(StreamToken::Done) => {
                        self.loading = false;
                        self.status.clear();
                        self.stream_rx = None;
                        break;
                    }
                    Ok(StreamToken::Error(e)) => {
                        if let Some(last) = self.messages.iter_mut().rev().find(|m| m.role == "assistant") {
                            last.content.push_str(&format!("\n[Stream interrupted: {e}]"));
                            self.conversation_cache = None;
                        }
                        self.loading = false;
                        self.status.clear();
                        self.stream_rx = None;
                        break;
                    }
                    Err(tokio::sync::mpsc::error::TryRecvError::Empty) => break,
                    Err(tokio::sync::mpsc::error::TryRecvError::Disconnected) => {
                        self.loading = false;
                        self.stream_rx = None;
                        break;
                    }
                }
            }
        }

        // Non-streaming API result
        match self.api_rx.try_recv() {
            Ok(result) => {
                self.loading = false;
                self.status.clear();
                if let Some(e) = result.error {
                    self.push_msg("error", &format!("⚠ {}", friendly_net_error(&e)));
                } else {
                    if !result.content.is_empty() {
                        self.push_msg("assistant", &result.content);
                    }
                    if !result.tool_calls.is_empty() {
                        self.pending_tool_dispatch = Some(result.tool_calls);
                    }
                }
            }
            Err(tokio::sync::mpsc::error::TryRecvError::Empty) => {}
            Err(tokio::sync::mpsc::error::TryRecvError::Disconnected) => {
                self.push_msg("error", "API worker died");
                self.loading = false;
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
                let msg = friendly_net_error(&e);
                self.push_msg("error", &format!("Could not load models ({msg}). Using default."));
                self.status = "Model list unavailable".into();
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::{App, Mode};

    #[test]
    fn test_mode_cycle() {
        assert!(matches!(Mode::Chat.cycle(), Mode::Plan));
        assert!(matches!(Mode::Plan.cycle(), Mode::Build));
        assert!(matches!(Mode::Build.cycle(), Mode::Chat));
        assert!(matches!(Mode::Chat.cycle().cycle().cycle(), Mode::Chat));
        assert!(!Mode::Chat.label().is_empty());
        assert!(!Mode::Plan.label().is_empty());
        assert!(!Mode::Build.label().is_empty());
        assert!(Mode::Build.tools_enabled());
        assert!(!Mode::Chat.tools_enabled());
        assert!(!Mode::Plan.tools_enabled());
        assert!(!Mode::Chat.system_prompt().is_empty());
        assert!(!Mode::Plan.system_prompt().is_empty());
        assert!(!Mode::Build.system_prompt().is_empty());
        assert_ne!(Mode::Chat.system_prompt(), Mode::Plan.system_prompt());
        assert_ne!(Mode::Plan.system_prompt(), Mode::Build.system_prompt());
        assert_ne!(Mode::Chat.system_prompt(), Mode::Build.system_prompt());
    }

    #[test]
    fn test_mode_system_prompt_contracts() {
        assert!(Mode::Build.system_prompt().to_lowercase().contains("tool"));
        assert!(Mode::Plan.system_prompt().to_lowercase().contains("plan"));
        let plan_prompt = Mode::Plan.system_prompt();
        assert!(plan_prompt.contains("NOT") || plan_prompt.contains("Do not") || plan_prompt.contains("do not"));
        assert!(!Mode::Chat.system_prompt().to_lowercase().contains("tool"));
    }

    #[tokio::test]
    async fn test_conversation_messages_filtering() {
        let mut app = App::new("test-key".into());
        // Fresh app: only system prompt
        let msgs = app.conversation_messages();
        assert_eq!(msgs.len(), 1);
        assert_eq!(msgs[0].role, "system");

        // After user message: system + user
        app.push_msg("user", "hi");
        let msgs = app.conversation_messages();
        assert_eq!(msgs.len(), 2);
        assert_eq!(msgs[1].role, "user");

        // system/error messages NOT included; tool/tool_result ARE included
        app.push_msg("system", "sys note");
        app.push_msg("error", "err msg");
        let msgs = app.conversation_messages();
        assert_eq!(msgs.len(), 2); // still just system prompt + user

        // tool_result IS included (mapped to role "tool")
        app.push_msg("tool_result", "tool output");
        let msgs = app.conversation_messages();
        assert_eq!(msgs.len(), 3);
        assert_eq!(msgs[2].role, "tool");

        // Insertion order preserved
        app.push_msg("assistant", "hello");
        app.push_msg("user", "world");
        let msgs = app.conversation_messages();
        // msgs: [system_prompt, user("hi"), tool("tool output"), assistant("hello"), user("world")]
        assert_eq!(msgs[3].role, "assistant");
        assert_eq!(msgs[4].role, "user");
    }

    #[test]
    fn test_validate_tool_args() {
        use serde_json::json;
        use super::validate_tool_args;

        assert!(validate_tool_args("read_file", &json!({"path": "foo.txt"})).is_ok());
        assert!(validate_tool_args("read_file", &json!({"path": ""})).is_err());
        assert!(validate_tool_args("read_file", &json!({})).is_err());
        assert!(validate_tool_args("write_file", &json!({"path": "f.txt", "content": "x"})).is_ok());
        assert!(validate_tool_args("write_file", &json!({"path": "f.txt"})).is_err());
        assert!(validate_tool_args("run_command", &json!({"command": "ls"})).is_ok());
        assert!(validate_tool_args("run_command", &json!({"command": ""})).is_err());
        assert!(validate_tool_args("list_directory", &json!({})).is_ok());
        assert!(validate_tool_args("list_directory", &json!({"path": "."})).is_ok());
    }
}
