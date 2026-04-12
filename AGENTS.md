# AGENTS.md

> Auto-generated codebase guide for AI agents. For detailed docs, see `.agents/summary/index.md`.

## Project Summary

nim-tui is a Rust terminal chat client for the NVIDIA NIM API. Single binary, 5 source files, async event loop with ratatui TUI.

## Directory Map

```
src/
├── main.rs       # Entry point — tokio runtime, crossterm terminal setup, event loop
├── app.rs        # App state struct, Mode enum (Chat/Plan/Build), tool execution
├── nim.rs        # NimClient HTTP client, all API types (Message, ChatRequest, ChatResponse, ToolCall)
├── commands.rs   # Slash command dispatch (/help, /clear, /models, /model, /mode, /quit)
└── ui.rs         # TUI rendering — 4-section layout, model picker popup, word-wrap
```

## Architecture at a Glance

```mermaid
graph LR
    main.rs -->|owns state| app.rs
    main.rs -->|dispatches cmds| commands.rs
    main.rs -->|renders| ui.rs
    app.rs -->|HTTP calls| nim.rs
    commands.rs -->|mutates| app.rs
    ui.rs -->|reads| app.rs
```

- **Event loop** in `main.rs`: 50ms poll, dispatches to command handler or message sender
- **State** lives entirely in `App` struct (all fields `pub`)
- **Rendering** is pure — `ui::draw(&App)` reads state immutably
- **API calls** block the event loop (no background tasks)

## Mode System

| Mode | Tools | System Prompt Focus |
|------|-------|-------------------|
| Chat | ❌ | Concise assistant |
| Plan | ❌ | Task breakdown, no execution |
| Build | ✅ | Agentic with tool access |

Cycle: `Chat → Plan → Build → Chat` via Tab or `/mode`.

## Build Mode Tools

Four tools defined in `nim.rs`, executed in `app.rs`:

| Tool | What it does | Implementation |
|------|-------------|----------------|
| `read_file` | Read file at path | `std::fs::read_to_string` |
| `write_file` | Write file (creates parent dirs) | `std::fs::write` |
| `run_command` | Shell command | `sh -c` via `std::process::Command` |
| `list_directory` | List dir entries | `std::fs::read_dir` |

Tool results are fed back to the API as a follow-up message for continuation.

## API Integration

- **Base URL**: `https://integrate.api.nvidia.com/v1`
- **Auth**: Bearer token from `NVIDIA_API_KEY` env var
- **Endpoints**: `GET /models`, `POST /chat/completions`
- **Default model**: `meta/llama-3.1-8b-instruct`
- **Streaming**: Not implemented (`stream: false` hardcoded), though `reqwest` stream feature is enabled

## Non-Obvious Details

- `ChatEntry.role` uses more values than the API `Message.role` — extra roles (`tool`, `tool_result`, `error`) are UI-only, never sent to the API
- `conversation_messages()` filters to only `user`/`assistant` roles when building API requests, prepending the mode-specific system prompt
- Tool call arguments arrive as a JSON string in `ToolCallFunction.arguments` — parsed with `serde_json::from_str` at execution time
- Model list is fetched lazily on first `/models` command and cached in `App.models`
- `futures` crate is declared in Cargo.toml but not imported in any source file
- No `.env`/`dotenv` support despite `.env.example` existing — API key must be a real env var

## Security Notes

- `run_command` executes arbitrary shell commands with no sandboxing or confirmation prompt
- `write_file` can write to any path the process has access to, with automatic parent directory creation
- API key is read from environment only — no config file, no hardcoded fallback

## Custom Instructions
<!-- This section is for human and agent-maintained operational knowledge.
     Add repo-specific conventions, gotchas, and workflow rules here.
     This section is preserved exactly as-is when re-running codebase-summary. -->
