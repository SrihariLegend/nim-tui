# Interfaces

<!-- metadata:type=interfaces, audience=ai-agents, scope=api-and-module-boundaries -->

## External API — NVIDIA NIM

### Authentication
- **Method**: Bearer token via `Authorization` header
- **Source**: `NVIDIA_API_KEY` environment variable

### Endpoints

#### GET /models
Lists available models on the NIM platform.

**Response** (`ModelsResponse`):
```json
{
  "data": [
    { "id": "meta/llama-3.1-8b-instruct" },
    { "id": "nvidia/nemotron-4-340b-instruct" }
  ]
}
```

#### POST /chat/completions
Sends a chat completion request with optional tool definitions.

**Request** (`ChatRequest`):
```json
{
  "model": "meta/llama-3.1-8b-instruct",
  "messages": [
    { "role": "system", "content": "..." },
    { "role": "user", "content": "..." }
  ],
  "tools": [
    {
      "type": "function",
      "function": {
        "name": "read_file",
        "description": "Read contents of a file",
        "parameters": { "type": "object", "properties": { "path": { "type": "string" } }, "required": ["path"] }
      }
    }
  ],
  "stream": false
}
```

**Response** (`ChatResponse`):
```json
{
  "choices": [
    {
      "message": {
        "content": "Here is the response...",
        "tool_calls": [
          {
            "function": {
              "name": "read_file",
              "arguments": "{\"path\": \"src/main.rs\"}"
            }
          }
        ]
      }
    }
  ]
}
```

### Tool Definitions (Build Mode)

Four tools are sent to the API when `tools_enabled` is true:

| Tool | Parameters | Required |
|------|-----------|----------|
| `read_file` | `path: string` | path |
| `write_file` | `path: string, content: string` | path, content |
| `run_command` | `command: string` | command |
| `list_directory` | `path: string` | path |

## Internal Module Interfaces

### app.rs Public API

```rust
// Mode enum
impl Mode {
    pub fn label(&self) -> &str;
    pub fn tools_enabled(&self) -> bool;
    pub fn system_prompt(&self) -> &str;
    pub fn cycle(&self) -> Self;
}

// App struct
impl App {
    pub fn new(api_key: String) -> Self;
    pub fn push_msg(&mut self, role: &str, content: &str);
    pub fn conversation_messages(&self) -> Vec<Message>;
    pub fn clear_context(&mut self);
    pub async fn send_message(&mut self);
    pub async fn fetch_models(&mut self);
}
```

### nim.rs Public API

```rust
impl NimClient {
    pub fn new(api_key: String) -> Self;
    pub async fn list_models(&self) -> Result<Vec<String>, String>;
    pub async fn chat(
        &self, model: &str, messages: &[Message], tools_enabled: bool
    ) -> Result<(String, Vec<ToolCall>), String>;
}
```

### commands.rs Public API

```rust
pub enum CmdResult { Handled, NotACommand }
pub async fn handle_command(app: &mut App) -> CmdResult;
```

### ui.rs Public API

```rust
pub fn draw(f: &mut Frame, app: &App);
```

## User Interface — Keybindings

| Context | Key | Action |
|---------|-----|--------|
| Normal | Tab | Cycle mode |
| Normal | Enter | Send message or execute command |
| Normal | ↑/↓ | Scroll chat (3 lines per press) |
| Normal | Ctrl+C / Esc | Quit |
| Normal | ←/→ | Move cursor in input |
| Normal | Backspace | Delete character |
| Model Picker | ↑/↓ | Navigate models |
| Model Picker | Enter | Select model |
| Model Picker | Esc | Close picker |
