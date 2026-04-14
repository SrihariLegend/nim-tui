# nim-tui

Minimal terminal chat client for the [NVIDIA NIM API](https://build.nvidia.com/).

## Features

- 3 modes: Chat, Plan, Build (agentic with tool calls)
- Streaming responses (SSE) in Chat and Plan modes
- Build mode tools: read/write files, run commands, list directories
- Tool confirmation prompts for destructive operations
- Model picker: browse and switch NIM models at runtime
- Session save/load
- Config file support (`~/.config/nim-tui/config.toml`)
- `.env` file support via dotenvy

## Setup

```bash
export NVIDIA_API_KEY=nvapi-your-key-here
cargo run
```

Or create a config file at `~/.config/nim-tui/config.toml`:

```toml
api_key = "nvapi-your-key-here"
default_model = "meta/llama-3.1-8b-instruct"
```

Get a free API key at [build.nvidia.com](https://build.nvidia.com/).

## Keybindings

| Key | Action |
|-----|--------|
| Tab | Cycle mode (Chat → Plan → Build) |
| Enter | Send message / execute slash command |
| Shift+Enter | Insert newline |
| ↑ / ↓ | Scroll chat history |
| ← / → | Move cursor in input |
| Esc | Cancel request / close picker / quit |
| Ctrl+C | Quit |

### Model Picker (opened via `/models`)

| Key | Action |
|-----|--------|
| ↑ / ↓ | Navigate model list |
| Enter | Select model |
| Esc | Close picker |

## Commands

| Command | Description |
|---------|-------------|
| `/help` | Show help |
| `/clear` | Clear conversation |
| `/models` | List & pick a model |
| `/model` | Show current model |
| `/mode` | Cycle mode |
| `/save` | Save session to disk |
| `/load` | Load session from disk |
| `/quit` | Exit |

## Modes

| Mode | Description | Tools |
|------|-------------|-------|
| Chat | General conversation | — |
| Plan | Task breakdown, no execution | — |
| Build | Agentic — reads/writes files, runs commands | ✓ |

## Build Mode Tools

| Tool | Description |
|------|-------------|
| `read_file` | Read contents of a file |
| `write_file` | Write contents to a file (creates parent dirs) |
| `run_command` | Execute a shell command |
| `list_directory` | List entries in a directory |

Destructive tools (`write_file`, `run_command`) require `y/n` confirmation. All tool paths are restricted to the working directory.

## Architecture

```
src/
├── main.rs       # Entry point, event loop, terminal setup
├── app.rs        # Application state, mode logic, tool execution
├── nim.rs        # NVIDIA NIM API client and types
├── commands.rs   # Slash command handler
├── channels.rs   # Message types for async API communication
├── config.rs     # Config file loading
└── ui.rs         # TUI rendering
```

Async event loop using `tokio` + `ratatui` + `crossterm`. API calls run on a background worker task. Streaming uses SSE via `reqwest`. See [AGENTS.md](AGENTS.md) for detailed architecture notes.

## Security

- `run_command` and `write_file` require user confirmation
- All file tool paths are validated against the working directory (no traversal)
- A basic safety filter blocks obviously dangerous commands (`rm -rf /`, `sudo`, etc.)
- API key is read from env var, config file, or `.env` — never hardcoded

## License

Not yet specified.
