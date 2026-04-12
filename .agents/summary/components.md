# Components

<!-- metadata:type=components, audience=ai-agents, scope=module-level -->

## Component Map

```mermaid
graph TB
    subgraph "main.rs — Orchestrator"
        M[Event Loop & Terminal Lifecycle]
    end

    subgraph "app.rs — Core Logic"
        APP[App struct — State Container]
        MODE[Mode enum — Chat/Plan/Build]
        TOOLS[Tool Executor — read/write/run/list]
    end

    subgraph "nim.rs — API Client"
        CLIENT[NimClient — HTTP wrapper]
        TYPES[API Types — Request/Response/Tool schemas]
    end

    subgraph "commands.rs — Command Handler"
        CMD[handle_command — Slash command dispatch]
    end

    subgraph "ui.rs — Renderer"
        UI[draw — Frame compositor]
        PICKER[Model Picker — Popup overlay]
    end

    M --> APP
    M --> CMD
    M --> UI
    APP --> CLIENT
    CMD --> APP
    UI --> APP
```

## main.rs — Entry Point & Event Loop

**Responsibility**: Terminal lifecycle management and input dispatch.

- Reads `NVIDIA_API_KEY` from environment (exits if missing)
- Initializes crossterm raw mode and alternate screen
- Creates `App` instance and enters the main loop
- Dispatches key events based on context:
  - Model picker open → picker navigation keys
  - Loading state → ignores input
  - Slash prefix → `handle_command()`
  - Otherwise → `send_message()` or text editing
- Cleans up terminal on exit

**Key behaviors**: 50ms poll interval, Ctrl+C/Esc to quit, Tab to cycle mode, Up/Down to scroll chat.

## app.rs — Application State & Logic

**Responsibility**: Owns all mutable state and core business logic.

### Mode enum
Tri-state mode system controlling behavior:

| Mode | System Prompt | Tools | Color |
|------|--------------|-------|-------|
| Chat | "helpful assistant, answer concisely" | ❌ | Cyan |
| Plan | "planning assistant, break down tasks, do NOT execute" | ❌ | Yellow |
| Build | "agentic coding assistant with tool access" | ✅ | Green |

### App struct
Central state container holding: NIM client, current mode, input buffer + cursor, message history, model selection, model picker state, loading flag, status text, scroll offset, quit flag.

### Tool Execution (Build mode only)
Four tools executed locally via `handle_tool_calls()`:

| Tool | Description | Implementation |
|------|------------|----------------|
| `read_file` | Read file contents | `std::fs::read_to_string` |
| `write_file` | Write file (creates parent dirs) | `std::fs::write` with `create_dir_all` |
| `run_command` | Execute shell command | `sh -c` via `std::process::Command` |
| `list_directory` | List directory entries | `std::fs::read_dir` |

After each tool execution, results are fed back to the API for continuation.

## nim.rs — NVIDIA NIM API Client

**Responsibility**: All HTTP communication with the NVIDIA NIM API.

### NimClient
Wraps `reqwest::Client` with API key for bearer auth.

**Methods**:
- `chat(model, messages, tools_enabled)` → `(String, Vec<ToolCall>)` — Sends chat completion request. When `tools_enabled`, includes tool definitions for the 4 Build-mode tools.
- `list_models()` → `Vec<String>` — Fetches available models from `/models` endpoint, returns sorted model IDs.

### API Endpoints
- `GET /models` — List available models
- `POST /chat/completions` — Chat completion (with optional tool definitions)

## commands.rs — Slash Command Handler

**Responsibility**: Parse and execute slash commands from user input.

| Command | Action |
|---------|--------|
| `/help` | Display help text |
| `/clear` | Clear conversation history |
| `/models` | Fetch models (if needed) and open picker |
| `/model` | Show current model name |
| `/mode` | Cycle to next mode |
| `/quit` | Set quit flag |

Returns `CmdResult::Handled` or `CmdResult::NotACommand`.

## ui.rs — TUI Renderer

**Responsibility**: Renders the entire UI from immutable `&App` state.

### Layout Structure
```mermaid
graph TB
    subgraph "Terminal Frame"
        TOP["Top Bar (1 row) — app name, mode, model"]
        CHAT["Chat Area (flexible) — message history"]
        INPUT["Input Box (3 rows) — text input with cursor"]
        STATUS["Status Bar (1 row) — hints, model, tool status"]
    end
    TOP --- CHAT --- INPUT --- STATUS
```

### Sub-components
- **draw_top_bar**: App name badge, mode label (color-coded), model name
- **draw_chat**: Message history with role-based prefixes and colors, word-wrap, scroll support, loading indicator
- **draw_input**: Bordered text input with mode label, cursor positioning
- **draw_status_bar**: Keybinding hints, short model name, tool on/off status
- **draw_model_picker**: Centered popup overlay with scrollable model list, highlight for selected/current model

### Message Role Styling

| Role | Prefix | Color |
|------|--------|-------|
| user | `❯ ` | Cyan |
| assistant | `  ` | White |
| system | `● ` | DarkGray |
| tool | `⚡ ` | Yellow |
| tool_result | `  ↳ ` | DarkGray |
| error | `✗ ` | Red |
