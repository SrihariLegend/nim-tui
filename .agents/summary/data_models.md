# Data Models

<!-- metadata:type=data-models, audience=ai-agents, scope=types-and-structures -->

## Type Relationship Diagram

```mermaid
classDiagram
    class App {
        +NimClient client
        +Mode mode
        +String input
        +usize cursor_pos
        +Vec~ChatEntry~ messages
        +String model
        +Vec~String~ models
        +bool model_picker_open
        +usize model_picker_index
        +bool loading
        +String status
        +u16 scroll_offset
        +bool should_quit
    }

    class Mode {
        <<enumeration>>
        Chat
        Plan
        Build
        +label() str
        +tools_enabled() bool
        +system_prompt() str
        +cycle() Mode
    }

    class ChatEntry {
        +String role
        +String content
    }

    class NimClient {
        -Client client
        -String api_key
        +chat() Result
        +list_models() Result
    }

    class Message {
        +String role
        +String content
    }

    class ChatRequest {
        -String model
        -Vec~Message~ messages
        -Option~Vec~Tool~~ tools
        -bool stream
    }

    class ChatResponse {
        +Vec~Choice~ choices
    }

    class Choice {
        +ResponseMessage message
    }

    class ResponseMessage {
        +Option~String~ content
        +Option~Vec~ToolCall~~ tool_calls
    }

    class ToolCall {
        +ToolCallFunction function
    }

    class ToolCallFunction {
        +String name
        +String arguments
    }

    class Tool {
        -String type
        -ToolFunction function
    }

    class ToolFunction {
        -String name
        -String description
        -Value parameters
    }

    class CmdResult {
        <<enumeration>>
        Handled
        NotACommand
    }

    App --> Mode
    App --> NimClient
    App *-- ChatEntry
    NimClient ..> ChatRequest : builds
    NimClient ..> ChatResponse : receives
    ChatRequest *-- Message
    ChatRequest o-- Tool
    Tool *-- ToolFunction
    ChatResponse *-- Choice
    Choice *-- ResponseMessage
    ResponseMessage o-- ToolCall
    ToolCall *-- ToolCallFunction
```

## Application State Types (app.rs)

### Mode
```rust
#[derive(Clone, Copy, PartialEq)]
pub enum Mode { Chat, Plan, Build }
```
Controls system prompt, tool availability, and UI color. Cycles: Chat → Plan → Build → Chat.

### ChatEntry
```rust
#[derive(Clone)]
pub struct ChatEntry {
    pub role: String,    // "user", "assistant", "system", "tool", "tool_result", "error"
    pub content: String,
}
```
Display-layer message. The `role` field uses more values than the API `Message.role` — extra roles (`system`, `tool`, `tool_result`, `error`) are for UI rendering only.

### App
Central state container. All fields are `pub` for direct access by `ui.rs` and `commands.rs`.

## API Types (nim.rs)

### Serialized (Request)

| Type | Derives | Purpose |
|------|---------|---------|
| `Message` | Serialize, Clone, Debug | Chat message sent to API |
| `ChatRequest` | Serialize | Full request body |
| `Tool` | Serialize | Tool definition wrapper |
| `ToolFunction` | Serialize | Tool name, description, JSON Schema parameters |

### Deserialized (Response)

| Type | Derives | Purpose |
|------|---------|---------|
| `ChatResponse` | Deserialize, Debug | Top-level response |
| `Choice` | Deserialize, Debug | Single completion choice |
| `ResponseMessage` | Deserialize, Debug | Message with optional content and tool_calls |
| `ToolCall` | Deserialize, Debug | Tool invocation from API |
| `ToolCallFunction` | Deserialize, Debug | Tool name + JSON arguments string |
| `ModelsResponse` | Deserialize | Model listing response |
| `ModelInfo` | Deserialize, Clone | Single model entry (id field) |

## Command Types (commands.rs)

### CmdResult
```rust
pub enum CmdResult { Handled, NotACommand }
```
Returned by `handle_command()` to indicate whether input was a recognized command.

## Key Design Notes

- `ChatEntry.role` is a superset of API roles — includes `tool`, `tool_result`, `error` for UI display
- `ToolCallFunction.arguments` is a JSON string that gets parsed with `serde_json::from_str` at execution time
- `ChatRequest.tools` is `Option<Vec<Tool>>` — `None` when tools are disabled, `Some(...)` in Build mode
- `ChatRequest.stream` is always `false` — streaming is not implemented
- All `App` fields are `pub`, enabling direct read access from rendering and command modules
