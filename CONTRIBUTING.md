# Contributing to nim-tui

## Prerequisites

- Rust toolchain (2021 edition) — install via [rustup](https://rustup.rs/)
- NVIDIA NIM API key — get one free at [build.nvidia.com](https://build.nvidia.com/)

## Development Setup

```bash
git clone <repo-url>
cd nim-tui
export NVIDIA_API_KEY=nvapi-your-key-here
cargo run
```

## Project Structure

```
src/
├── main.rs       # Entry point, event loop, terminal setup/teardown
├── app.rs        # App state, Mode enum, tool execution logic
├── nim.rs        # NIM API client, all request/response types, tool definitions
├── commands.rs   # Slash command parsing and dispatch
└── ui.rs         # TUI rendering (layout, widgets, model picker)
```

## Architecture Overview

Single-threaded async event loop. Key design rules:

- **State ownership**: All mutable state lives in the `App` struct (`app.rs`). All fields are `pub`.
- **Pure rendering**: `ui::draw(&App)` reads state immutably — never mutate state in the renderer.
- **API isolation**: All HTTP communication goes through `NimClient` in `nim.rs`.
- **Command dispatch**: Slash commands are handled in `commands.rs`, which mutates `App` directly.

## Adding a New Slash Command

1. Add a match arm in `handle_command()` in `commands.rs`
2. Implement the logic (mutate `app` directly or call async methods)
3. Update the `/help` text in the same file

## Adding a New Build Mode Tool

1. Add the `Tool` definition in `NimClient::chat()` in `nim.rs` (follow the existing pattern)
2. Add a match arm in `App::handle_tool_calls()` in `app.rs`
3. The tool result is automatically fed back to the API for continuation

## Adding a New Mode

1. Add a variant to the `Mode` enum in `app.rs`
2. Implement `label()`, `tools_enabled()`, `system_prompt()`, and update `cycle()`
3. Add a color mapping in `mode_color()` in `ui.rs`

## Key Conventions

- **Error display**: Use `app.push_msg("error", &message)` for user-visible errors
- **Status updates**: Set `app.status` for transient status bar messages
- **Message roles**: `user`, `assistant`, `system` are API-compatible; `tool`, `tool_result`, `error` are UI-only (filtered out by `conversation_messages()`)

## Known Limitations

- API calls block the UI (no background tasks)
- No test suite
- No streaming support (infrastructure partially in place via `reqwest` stream feature)
- `futures` crate is declared but unused
- `.env.example` exists but no `dotenv` support — API key must be a real environment variable
