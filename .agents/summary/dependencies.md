# Dependencies

<!-- metadata:type=dependencies, audience=ai-agents, scope=external-crates -->

## Dependency Overview

```mermaid
graph TB
    subgraph "nim-tui"
        APP[Application]
    end

    subgraph "TUI Layer"
        RAT[ratatui 0.29<br/>TUI framework]
        CT[crossterm 0.28<br/>Terminal backend]
    end

    subgraph "Network Layer"
        REQ[reqwest 0.12<br/>HTTP client]
        TOK[tokio 1<br/>Async runtime]
        FUT[futures 0.3<br/>Async utilities]
    end

    subgraph "Serialization"
        SER[serde 1<br/>Serialize/Deserialize]
        SJ[serde_json 1<br/>JSON handling]
    end

    APP --> RAT
    APP --> CT
    APP --> REQ
    APP --> TOK
    APP --> SER
    APP --> SJ
    APP --> FUT
    RAT --> CT
    REQ --> TOK
```

## Direct Dependencies

### ratatui 0.29
- **Purpose**: TUI widget framework for building the terminal interface
- **Used in**: `ui.rs` — layout, widgets (Paragraph, List, Block), styling, frame rendering
- **Features**: Default

### crossterm 0.28
- **Purpose**: Cross-platform terminal manipulation (raw mode, alternate screen, events)
- **Used in**: `main.rs` — terminal setup/teardown, event polling and reading
- **Features**: Default

### reqwest 0.12
- **Purpose**: Async HTTP client for NVIDIA NIM API communication
- **Used in**: `nim.rs` — GET /models, POST /chat/completions with bearer auth
- **Features**: `json` (JSON request/response bodies), `stream` (enabled but not currently used)

### tokio 1
- **Purpose**: Async runtime powering the application
- **Used in**: `main.rs` — `#[tokio::main]` attribute on entry point
- **Features**: `full` (all tokio features enabled)

### serde 1
- **Purpose**: Serialization/deserialization framework
- **Used in**: `nim.rs` — derive macros on all API types
- **Features**: `derive` (procedural macros for Serialize/Deserialize)

### serde_json 1
- **Purpose**: JSON parsing and generation
- **Used in**: `nim.rs` — tool parameter schemas via `serde_json::json!()` macro; `app.rs` — parsing tool call arguments

### futures 0.3
- **Purpose**: Async utilities and combinators
- **Used in**: Listed as dependency but not directly imported in current source files (likely a transitive requirement or reserved for future streaming support)

## Standard Library Usage

| Module | Used In | Purpose |
|--------|---------|---------|
| `std::env` | main.rs | Read `NVIDIA_API_KEY` |
| `std::io` | main.rs | stdout for terminal backend |
| `std::fs` | app.rs | File read/write for tool execution |
| `std::process::Command` | app.rs | Shell command execution for `run_command` tool |
| `std::path::Path` | app.rs | Parent directory creation for `write_file` tool |

## Notes

- The `reqwest` `stream` feature is enabled in Cargo.toml but streaming (`ChatRequest.stream`) is hardcoded to `false`. This suggests streaming support may be planned.
- `tokio` uses the `full` feature set, which is broader than strictly necessary. A minimal feature set could reduce compile time.
- `futures` crate is declared but not visibly used in current source — may be a leftover or intended for future streaming.
