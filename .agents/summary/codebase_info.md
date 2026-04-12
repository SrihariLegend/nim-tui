# Codebase Information

<!-- metadata:type=overview, audience=ai-agents, scope=project-wide -->

## Project Identity

- **Name**: nim-tui (`nim_tui` crate)
- **Version**: 0.1.0
- **Rust Edition**: 2021
- **License**: Not specified
- **Description**: Minimal terminal UI chat client for the NVIDIA NIM API, inspired by Kiro/Claude Code

## Technology Stack

| Layer | Technology | Version |
|-------|-----------|---------|
| Language | Rust | 2021 edition |
| TUI Framework | ratatui | 0.29 |
| Terminal Backend | crossterm | 0.28 |
| HTTP Client | reqwest | 0.12 (json, stream features) |
| Async Runtime | tokio | 1 (full features) |
| Serialization | serde + serde_json | 1 |
| Async Utilities | futures | 0.3 |

## Repository Structure

```
nim-tui/
├── Cargo.toml          # Package manifest and dependencies
├── Cargo.lock          # Dependency lock file
├── .env.example        # Environment variable template (NVIDIA_API_KEY)
├── .gitignore          # Ignores /target
├── README.md           # Project documentation
└── src/
    ├── main.rs         # Entry point, event loop, terminal setup
    ├── app.rs          # Application state, mode logic, tool execution
    ├── nim.rs          # NVIDIA NIM API client and types
    ├── commands.rs     # Slash command handler
    └── ui.rs           # TUI rendering (layout, widgets, model picker)
```

## Configuration

- **Environment Variable**: `NVIDIA_API_KEY` — required, set before running
- **Default Model**: `meta/llama-3.1-8b-instruct`
- **API Base URL**: `https://integrate.api.nvidia.com/v1`

## Build & Run

```bash
export NVIDIA_API_KEY=nvapi-your-key-here
cargo run
```

## Programming Languages

| Language | Files | Purpose |
|----------|-------|---------|
| Rust | 5 | All application source code |
| TOML | 1 | Cargo.toml package manifest |
