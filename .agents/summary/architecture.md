# Architecture

<!-- metadata:type=architecture, audience=ai-agents, scope=system-design -->

## Overview

nim-tui is a single-binary Rust terminal application following a synchronous event-loop architecture. The application reads user input, dispatches to either command handling or async API calls, and re-renders the UI each frame.

## High-Level Architecture

```mermaid
graph TB
    subgraph Terminal
        A[crossterm Event Loop] --> B[Key Event Dispatch]
    end

    subgraph Application
        B --> C[Command Handler<br/>commands.rs]
        B --> D[App State & Logic<br/>app.rs]
        D --> E[Message Send]
        E --> F[Tool Call Handler]
    end

    subgraph External
        E --> G[NIM API Client<br/>nim.rs]
        F --> G
        G --> H[NVIDIA NIM API<br/>integrate.api.nvidia.com/v1]
    end

    subgraph Rendering
        D --> I[UI Renderer<br/>ui.rs]
        I --> J[ratatui Terminal]
    end
```

## Module Dependency Graph

```mermaid
graph LR
    main.rs --> app.rs
    main.rs --> commands.rs
    main.rs --> ui.rs
    app.rs --> nim.rs
    commands.rs --> app.rs
    ui.rs --> app.rs
```

## Design Patterns

### Event Loop (main.rs)
The application uses a poll-based event loop with 50ms tick rate. Each iteration:
1. Renders the current frame via `ui::draw()`
2. Polls for terminal events via `crossterm::event::poll()`
3. Dispatches key events to either the model picker, command handler, or app logic

### State Machine — Mode System (app.rs)
The `Mode` enum (`Chat → Plan → Build`) acts as a state machine controlling:
- System prompt selection
- Tool availability (only Build mode enables tools)
- UI color theming

### Request-Response with Tool Loop (app.rs)
In Build mode, the chat flow supports an agentic tool-calling loop:
1. Send user message + tool definitions to API
2. If API returns `tool_calls`, execute each tool locally
3. Feed tool results back to the API for continuation

```mermaid
sequenceDiagram
    participant User
    participant App
    participant NIM as NIM API

    User->>App: Enter message
    App->>NIM: POST /chat/completions (with tools)
    NIM-->>App: Response + tool_calls
    App->>App: Execute tool locally
    App->>NIM: POST /chat/completions (with tool result)
    NIM-->>App: Final response
    App->>User: Display response
```

### Separation of Concerns
- **State**: `app.rs` owns all mutable application state
- **Rendering**: `ui.rs` is a pure rendering layer that reads `&App` immutably
- **I/O**: `nim.rs` encapsulates all HTTP communication
- **Commands**: `commands.rs` handles slash-command parsing and dispatch
- **Orchestration**: `main.rs` ties everything together in the event loop

## Concurrency Model

The application uses `tokio` as its async runtime but runs a single-threaded event loop. Async operations (API calls) are `await`ed inline, blocking the UI during network requests. The `loading` flag on `App` prevents user input during API calls.
