# Workflows

<!-- metadata:type=workflows, audience=ai-agents, scope=runtime-behavior -->

## Application Startup

```mermaid
flowchart TD
    A[Read NVIDIA_API_KEY env var] -->|Missing| B[Print error, exit 1]
    A -->|Present| C[Enable raw mode + alternate screen]
    C --> D[Create App with API key]
    D --> E[Enter event loop]
    E --> F{Poll event 50ms}
    F -->|No event| E
    F -->|Key event| G[Dispatch key]
    G --> E
    E -->|should_quit or Ctrl+C| H[Disable raw mode, restore screen]
```

## Message Send Flow

```mermaid
sequenceDiagram
    participant User
    participant App
    participant NimClient
    participant NIM as NVIDIA NIM API

    User->>App: Press Enter (non-empty, non-slash input)
    App->>App: push_msg("user", input)
    App->>App: Set loading=true, status="Thinking..."
    App->>App: Build conversation_messages() with system prompt
    App->>NimClient: chat(model, messages, tools_enabled)
    NimClient->>NIM: POST /chat/completions
    NIM-->>NimClient: ChatResponse
    NimClient-->>App: (content, tool_calls)

    alt Has content
        App->>App: push_msg("assistant", content)
    end

    alt Has tool_calls (Build mode)
        App->>App: handle_tool_calls(tool_calls)
    end

    App->>App: Set loading=false, clear status
```

## Tool Call Execution (Build Mode)

```mermaid
sequenceDiagram
    participant App
    participant FS as Local Filesystem
    participant Shell as sh -c
    participant NIM as NVIDIA NIM API

    loop For each tool_call
        App->>App: Parse arguments JSON
        App->>App: push_msg("tool", "⚡ name(args)")

        alt read_file
            App->>FS: read_to_string(path)
            FS-->>App: file contents or error
        else write_file
            App->>FS: create_dir_all(parent) + write(path, content)
            FS-->>App: success or error
        else run_command
            App->>Shell: Command::new("sh").arg("-c").arg(cmd)
            Shell-->>App: stdout + stderr
        else list_directory
            App->>FS: read_dir(path)
            FS-->>App: entry names joined by newline
        end

        App->>App: push_msg("tool_result", result)
        App->>App: Build messages + tool result as user message
        App->>NIM: POST /chat/completions (with tool result)
        NIM-->>App: Continuation response
        App->>App: push_msg("assistant", content)
    end
```

## Slash Command Flow

```mermaid
flowchart TD
    A[User presses Enter] --> B{Input starts with /}
    B -->|No| C[send_message]
    B -->|Yes| D[handle_command]
    D --> E{Match command}
    E -->|/help| F[Display help text]
    E -->|/clear| G[Clear message history]
    E -->|/models| H{Models cached?}
    H -->|No| I[fetch_models from API]
    H -->|Yes| J[Open model picker popup]
    I --> J
    E -->|/model| K[Show current model name]
    E -->|/mode| L[Cycle mode + notify]
    E -->|/quit| M[Set should_quit]
    E -->|Unknown| N[Show error message]
```

## Model Selection Flow

```mermaid
sequenceDiagram
    participant User
    participant App
    participant NIM as NVIDIA NIM API

    User->>App: /models command
    App->>NIM: GET /models
    NIM-->>App: ModelsResponse (list of model IDs)
    App->>App: Sort and store models, open picker

    loop Model Picker Open
        User->>App: ↑/↓ to navigate
        App->>App: Update model_picker_index
    end

    User->>App: Enter to select
    App->>App: Set model, close picker
    App->>App: push_msg("system", "Model set to ...")
```

## Mode Cycling

```mermaid
stateDiagram-v2
    [*] --> Chat : App::new()
    Chat --> Plan : Tab / /mode
    Plan --> Build : Tab / /mode
    Build --> Chat : Tab / /mode

    state Chat {
        [*] : No tools, concise assistant
    }
    state Plan {
        [*] : No tools, planning only
    }
    state Build {
        [*] : Tools enabled, agentic
    }
```

## Key Event Dispatch

```mermaid
flowchart TD
    A[Key Event] --> B{Model picker open?}
    B -->|Yes| C{Key}
    C -->|Esc| D[Close picker]
    C -->|Up/Down| E[Navigate picker]
    C -->|Enter| F[Select model]

    B -->|No| G{Loading?}
    G -->|Yes| H[Ignore input]
    G -->|No| I{Key}
    I -->|Ctrl+C| J[Break loop]
    I -->|Esc| K[Set should_quit]
    I -->|Tab| L[Cycle mode]
    I -->|Enter| M{Starts with /}
    M -->|Yes| N[handle_command]
    M -->|No| O[send_message]
    I -->|Char| P[Insert at cursor]
    I -->|Backspace| Q[Delete before cursor]
    I -->|Left/Right| R[Move cursor]
    I -->|Up/Down| S[Scroll chat ±3]
```
