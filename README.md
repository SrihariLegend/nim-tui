# nim-tui

Minimal terminal UI chat client for the [NVIDIA NIM API](https://build.nvidia.com/), inspired by Kiro/Claude Code.

## Features

- **3 modes**: Chat (conversation), Plan (task breakdown), Build (agentic with tool calls)
- **Build mode tools**: Read/write files, run shell commands, list directories — results fed back to the model for continuation
- **Model picker**: Browse and switch between all available NIM models at runtime
- **Slash commands**: `/help`, `/clear`, `/models`, `/model`, `/mode`, `/quit`

## Setup

```bash
export NVIDIA_API_KEY=nvapi-your-key-here
cargo run
```

Get a free API key at [build.nvidia.com](https://build.nvidia.com/).

## Keybindings

| Key | Action |
|-----|--------|
| Tab | Cycle mode (Chat → Plan → Build) |
| Enter | Send message / execute slash command |
| ↑ / ↓ | Scroll chat history |
| ← / → | Move cursor in input |
| Ctrl+C / Esc | Quit |

### Model Picker (opened via `/models`)

| Key | Action |
|-----|--------|
| ↑ / ↓ | Navigate model list |
| Enter | Select model |
| Esc | Close picker |

## Modes

| Mode | Description | Tools |
|------|-------------|-------|
| **Chat** | General conversation | ❌ |
| **Plan** | Breaks down tasks into steps, no execution | ❌ |
| **Build** | Agentic mode — reads/writes files, runs commands | ✅ |

## Build Mode Tools

When in Build mode, the model can invoke these tools which execute locally:

| Tool | Description |
|------|-------------|
| `read_file` | Read contents of a file |
| `write_file` | Write contents to a file (creates parent directories) |
| `run_command` | Execute a shell command |
| `list_directory` | List entries in a directory |

## Architecture

```
src/
├── main.rs       # Entry point, event loop, terminal setup
├── app.rs        # Application state, mode logic, tool execution
├── nim.rs        # NVIDIA NIM API client and types
├── commands.rs   # Slash command handler
└── ui.rs         # TUI rendering and layout
```

Single-threaded async event loop using `tokio` + `ratatui` + `crossterm`. See [AGENTS.md](AGENTS.md) for detailed architecture notes.

## Configuration

| Setting | Source | Default |
|---------|--------|---------|
| API Key | `NVIDIA_API_KEY` env var | (required) |
| Model | Runtime selection via `/models` | `meta/llama-3.1-8b-instruct` |
| Mode | Tab key or `/mode` command | Chat |

## Security Considerations

Build mode tools execute with the same permissions as the nim-tui process:
- `run_command` runs arbitrary shell commands without confirmation
- `write_file` can write to any accessible path

Use Build mode with the same caution you'd apply to any agentic coding tool.

## License

Not yet specified.
