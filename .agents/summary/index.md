# nim-tui Documentation Index

<!-- metadata:type=index, audience=ai-agents, scope=knowledge-base-root -->

## How to Use This Documentation

This index is the **primary entry point** for AI assistants working with the nim-tui codebase. It contains enough metadata to determine which file holds the detailed information you need. Start here, then consult specific files as needed.

### Quick Reference — Which File to Read

| Question | File |
|----------|------|
| What is this project? What tech stack? | [codebase_info.md](codebase_info.md) |
| How is the system designed? What patterns are used? | [architecture.md](architecture.md) |
| What does each module do? | [components.md](components.md) |
| What APIs exist? What are the module boundaries? | [interfaces.md](interfaces.md) |
| What are the data types and structures? | [data_models.md](data_models.md) |
| How does feature X work at runtime? | [workflows.md](workflows.md) |
| What external crates are used and why? | [dependencies.md](dependencies.md) |
| Any known gaps or issues in the docs? | [review_notes.md](review_notes.md) |

---

## Table of Contents

### 1. [codebase_info.md](codebase_info.md) — Project Overview
Basic project identity, technology stack, repository structure, configuration, and build instructions. Start here for orientation.

**Key facts**: Rust 2021 edition, single binary, 5 source files in `src/`, requires `NVIDIA_API_KEY` env var, default model is `meta/llama-3.1-8b-instruct`.

### 2. [architecture.md](architecture.md) — System Architecture
High-level architecture diagram, module dependency graph, design patterns (event loop, state machine, request-response with tool loop), separation of concerns, and concurrency model.

**Key insight**: Single-threaded async event loop. UI blocks during API calls. Modules have clear separation — `ui.rs` reads state immutably, `app.rs` owns all mutation, `nim.rs` handles all HTTP.

### 3. [components.md](components.md) — Module Details
Detailed breakdown of each module's responsibility, the Mode system (Chat/Plan/Build), tool execution table, slash commands, UI layout structure, and message role styling.

**Key insight**: Build mode enables 4 local tools (read_file, write_file, run_command, list_directory). The UI has 4 vertical sections: top bar, chat area, input box, status bar. Model picker is a centered popup overlay.

### 4. [interfaces.md](interfaces.md) — APIs & Boundaries
External API documentation (NVIDIA NIM endpoints, request/response schemas, tool definitions), internal module public APIs with Rust signatures, and keybinding reference.

**Key insight**: Two API endpoints — GET /models and POST /chat/completions. Tool definitions use JSON Schema. Internal APIs are minimal — each module exposes only what's needed.

### 5. [data_models.md](data_models.md) — Types & Structures
Complete type relationship diagram, all structs/enums with field details, serialization traits, and design notes about type distinctions.

**Key insight**: `ChatEntry.role` is a superset of API `Message.role` — includes UI-only roles (tool, tool_result, error). `ToolCallFunction.arguments` is a JSON string parsed at execution time. All `App` fields are `pub`.

### 6. [workflows.md](workflows.md) — Runtime Behavior
Sequence diagrams and flowcharts for: startup, message sending, tool call execution, slash commands, model selection, mode cycling, and key event dispatch.

**Key insight**: Tool calls create a feedback loop — execute locally, then send results back to the API for continuation. Model list is fetched lazily on first `/models` command and cached.

### 7. [dependencies.md](dependencies.md) — External Crates
Dependency graph, detailed description of each crate's purpose and usage location, standard library usage, and notes about unused features.

**Key insight**: `reqwest` stream feature and `futures` crate are declared but not actively used — likely reserved for future streaming support. `tokio` uses `full` features.

---

## Cross-Reference Guide

- **Adding a new tool**: See [components.md](components.md) for tool table → [interfaces.md](interfaces.md) for tool schema format → [workflows.md](workflows.md) for execution flow → [data_models.md](data_models.md) for ToolCall types
- **Adding a new slash command**: See [components.md](components.md) for command table → [interfaces.md](interfaces.md) for `handle_command` signature → [workflows.md](workflows.md) for command dispatch flow
- **Changing the UI layout**: See [components.md](components.md) for layout structure → [data_models.md](data_models.md) for App fields used in rendering
- **Adding a new mode**: See [data_models.md](data_models.md) for Mode enum → [components.md](components.md) for mode behavior table → [workflows.md](workflows.md) for mode cycling state diagram
- **Modifying API integration**: See [interfaces.md](interfaces.md) for endpoint schemas → [data_models.md](data_models.md) for request/response types → [architecture.md](architecture.md) for client design
