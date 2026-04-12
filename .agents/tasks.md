# nim-tui Production Readiness — Atomic Task Breakdown

> Generated from `.agents/summary/architecture_analysis.md`
> Every requirement, every edge case, every bug — covered.
> Tasks are ordered by dependency. A junior with zero context can execute these.

---

## STEP 1 — Coverage Map

```json
{
  "coverage_map": {
    "BOTTLENECK_1__ui_blocks_during_api_calls": {
      "B1_T1": "async_channel_api_dispatch",
      "B1_T2": "event_loop_nonblocking_receive",
      "B1_T3": "cancel_inflight_request",
      "B1_T4": "loading_state_allows_ctrl_c"
    },
    "BOTTLENECK_2__tool_execution_blocks_main": {
      "B2_T1": "tool_execution_timeout",
      "B2_T2": "tool_spawn_separate_task",
      "B2_T3": "user_confirmation_destructive_tools",
      "B2_T4": "run_command_sandboxing"
    },
    "BOTTLENECK_3__no_message_pagination": {
      "B3_T1": "conversation_sliding_window",
      "B3_T2": "token_count_estimation",
      "B3_T3": "scroll_offset_bounds_clamping"
    },
    "GAP__no_error_resilience": {
      "R1_T1": "api_retry_with_backoff",
      "R1_T2": "tool_argument_parse_validation",
      "R1_T3": "graceful_degradation_on_network_failure",
      "R1_T4": "empty_choices_array_handling"
    },
    "GAP__no_observability": {
      "O1_T1": "add_tracing_crate_and_file_appender",
      "O1_T2": "instrument_api_calls",
      "O1_T3": "instrument_tool_executions",
      "O1_T4": "log_mode_transitions_and_commands"
    },
    "GAP__no_tests": {
      "TS_T1": "unit_test_wrap_text",
      "TS_T2": "unit_test_mode_cycle",
      "TS_T3": "unit_test_mode_system_prompt",
      "TS_T4": "unit_test_conversation_messages_filtering",
      "TS_T5": "unit_test_handle_command_dispatch",
      "TS_T6": "unit_test_tool_argument_parsing_edge_cases"
    },
    "GAP__no_persistence": {
      "P1_T1": "config_file_struct_and_loader",
      "P1_T2": "session_save_and_restore",
      "P1_T3": "api_key_from_config_file_fallback"
    },
    "GAP__no_streaming": {
      "S1_T1": "enable_sse_streaming_response",
      "S1_T2": "incremental_token_render",
      "S1_T3": "remove_unused_futures_or_use_it"
    },
    "BUG__input_handling": {
      "IH_T1": "cursor_pos_unicode_safety",
      "IH_T2": "input_length_limit",
      "IH_T3": "multiline_input_support"
    },
    "BUG__ui_edge_cases": {
      "UI_T1": "wrap_text_preserves_leading_whitespace",
      "UI_T2": "model_picker_scroll_overflow",
      "UI_T3": "empty_model_list_picker_guard"
    },
    "BUG__tool_loop_correctness": {
      "TL_T1": "tool_result_uses_tool_role_not_user",
      "TL_T2": "recursive_tool_call_depth_limit",
      "TL_T3": "read_file_size_limit",
      "TL_T4": "list_directory_sorted_output",
      "TL_T5": "write_file_path_traversal_guard"
    },
    "BUG__command_system": {
      "CS_T1": "unknown_command_arg_passthrough",
      "CS_T2": "cmd_result_not_a_command_dead_code_removal"
    },
    "SECURITY__build_mode_risks": {
      "SEC_T1": "build_mode_warning_on_entry",
      "SEC_T2": "path_allowlist_for_file_tools"
    }
  }
}
```

---

## STEP 2 — Full Task Cards

---

### B1_T1 — async_channel_api_dispatch

| Field | Value |
|---|---|
| **File(s)** | `app.rs`, new file `src/channels.rs`, `main.rs` |
| **Inputs** | `App` struct, `NimClient` (already Clone), `tokio::sync::mpsc` |
| **Outputs** | New fields on `App`: `api_tx: mpsc::Sender<ApiRequest>`, `api_rx: mpsc::Receiver<ApiResult>`. New structs `ApiRequest`, `ApiResult` in `channels.rs` |
| **Dependencies** | None |

**Specific Constraints:**

1. Create `src/channels.rs` with exactly these structs:
   ```rust
   pub struct ApiRequest {
       pub model: String,
       pub messages: Vec<Message>,
       pub tools_enabled: bool,
   }
   pub struct ApiResult {
       pub content: String,
       pub tool_calls: Vec<ToolCall>,
       pub error: Option<String>,
   }
   ```
2. Add `mod channels;` to `main.rs`.
3. Create a bounded `mpsc` channel with capacity `1` — only one inflight request at a time.
4. In `send_message()`, instead of `self.client.chat(...).await`, send an `ApiRequest` through the sender.
5. Spawn a `tokio::spawn` task in `App::new()` that loops on the receiver, calls `client.chat()`, and sends `ApiResult` back through a second channel.
6. Clone `NimClient` into the spawned task — do NOT move it.
7. The spawned task must NOT panic. Wrap the entire body in a match. On any error, send `ApiResult { error: Some(e.to_string()), .. }`.

---

### B1_T2 — event_loop_nonblocking_receive

| Field | Value |
|---|---|
| **File(s)** | `main.rs`, `app.rs` |
| **Inputs** | `mpsc::Receiver<ApiResult>`, `App` |
| **Outputs** | Modified event loop in `main.rs`; new method `App::try_receive_api_result()` |
| **Dependencies** | `B1_T1` |

**Specific Constraints:**

1. After `terminal.draw()` and BEFORE `event::poll()`, call `app.try_receive_api_result()`.
2. `try_receive_api_result()` must use `try_recv()` — NOT `.await`. This is non-blocking.
3. On `Ok(result)`: set `app.loading = false`, push assistant message, handle tool_calls if any, clear status.
4. On `Err(TryRecvError::Empty)`: do nothing. No result yet.
5. On `Err(TryRecvError::Disconnected)`: push error message `"API worker died"`, set `loading = false`.
6. Do NOT change the 50ms poll interval.
7. The event loop must remain synchronous from crossterm's perspective.

---

### B1_T3 — cancel_inflight_request

| Field | Value |
|---|---|
| **File(s)** | `app.rs`, `channels.rs`, `Cargo.toml` |
| **Inputs** | `tokio_util::sync::CancellationToken` |
| **Outputs** | New field `App::cancel_token: Option<CancellationToken>`. New keybinding: Esc during loading cancels request. |
| **Dependencies** | `B1_T1`, `B1_T2` |

**Specific Constraints:**

1. Add `tokio-util` to `Cargo.toml`.
2. When `send_message()` dispatches a request, create a new `CancellationToken`, store in `self.cancel_token`.
3. Pass the token clone into the spawned API task.
4. In the API task, use `tokio::select!` between `chat()` and `token.cancelled()`.
5. If cancelled: return `ApiResult { error: Some("Request cancelled by user".into()), .. }`.
6. In `main.rs`: when `app.loading == true` AND user presses Esc, call `app.cancel_current_request()`.
7. `cancel_current_request()`: `self.cancel_token.take().map(|t| t.cancel()); self.loading = false; self.status = "Cancelled".into();`
8. Push system message `"Request cancelled"`.

---

### B1_T4 — loading_state_allows_ctrl_c

| Field | Value |
|---|---|
| **File(s)** | `main.rs` |
| **Inputs** | Current event loop (lines 64-99) |
| **Outputs** | Ctrl+C and Esc work during loading state |
| **Dependencies** | None (can be done independently) |

**Specific Constraints:**

1. Currently `if app.loading { continue; }` is on line 68, BEFORE the match that checks Ctrl+C. This means Ctrl+C is swallowed during loading.
2. Replace the loading guard with a filtered match:
   ```rust
   if app.loading {
       match key.code {
           KeyCode::Char('c') if key.modifiers.contains(KeyModifiers::CONTROL) => break,
           KeyCode::Esc => { /* cancel logic from B1_T3, or just ignore for now */ }
           _ => continue,
       }
       continue;
   }
   ```
3. This is a ~5-line change. Do NOT refactor anything else in the event loop.

---

### B2_T1 — tool_execution_timeout

| Field | Value |
|---|---|
| **File(s)** | `app.rs` |
| **Inputs** | `tokio::time::timeout`, `std::time::Duration` |
| **Outputs** | Modified `handle_tool_calls()` — each tool wrapped in a timeout |
| **Dependencies** | None |

**Specific Constraints:**

1. Add `const TOOL_TIMEOUT_SECS: u64 = 30;` at the top of `app.rs`.
2. Since current tool code uses blocking `std::fs` and `std::process::Command`, you MUST wrap them in `tokio::task::spawn_blocking()` first.
3. Then wrap the `spawn_blocking` in `tokio::time::timeout(Duration::from_secs(TOOL_TIMEOUT_SECS), ...)`.
4. On timeout: return string `"Tool {name} timed out after 30s"` as the tool result. Do NOT panic. Do NOT abort.
5. On `JoinError` from `spawn_blocking`: return `"Tool {name} execution failed: {error}"`.

---

### B2_T2 — tool_spawn_separate_task

| Field | Value |
|---|---|
| **File(s)** | `app.rs` |
| **Inputs** | `tokio::task::spawn_blocking` |
| **Outputs** | Each tool match arm body runs inside `spawn_blocking` |
| **Dependencies** | `B2_T1` (combined implementation) |

**Specific Constraints:**

1. Extract each tool match arm body into a closure passed to `spawn_blocking`:
   - `read_file`: `spawn_blocking(move || std::fs::read_to_string(path))`
   - `write_file`: `spawn_blocking(move || std::fs::write(path, content))`
   - `run_command`: `spawn_blocking(move || Command::new("sh").arg("-c").arg(cmd).output())`
   - `list_directory`: `spawn_blocking(move || std::fs::read_dir(path))`
2. All path/content strings must be `.to_string()` / cloned into the closure — they are moved.
3. The `.await` on `spawn_blocking` is fine because `handle_tool_calls` is already async.
4. Do NOT change the function signature of `handle_tool_calls`.

---

### B2_T3 — user_confirmation_destructive_tools

| Field | Value |
|---|---|
| **File(s)** | `app.rs`, `main.rs` |
| **Inputs** | `App`, `ToolCall` |
| **Outputs** | New field `App::pending_tool_confirmation: Option<PendingTool>`. New struct `PendingTool`. |
| **Dependencies** | `B2_T2` |

**Specific Constraints:**

1. Destructive tools: `write_file`, `run_command`. Safe tools: `read_file`, `list_directory` — no confirmation.
2. When `handle_tool_calls` encounters a destructive tool, set `pending_tool_confirmation` and return early.
3. Push system message: `"⚠ Confirm {tool_name}({args})? [y/n]"`.
4. In `main.rs` event loop: if `app.pending_tool_confirmation.is_some()`, intercept `y` and `n` keypresses.
5. On `y`: take the pending tool, execute it, continue with remaining_calls.
6. On `n`: push system message `"Tool {name} skipped by user"`, continue with remaining_calls.
7. On any other key: push `"Press y to confirm or n to skip"`.
8. `PendingTool` struct: `{ tool_call: ToolCall, remaining_calls: Vec<ToolCall> }`.

---

### B2_T4 — run_command_sandboxing

| Field | Value |
|---|---|
| **File(s)** | `app.rs` |
| **Inputs** | None |
| **Outputs** | New const `BLOCKED_PATTERNS`, modified `run_command` match arm |
| **Dependencies** | None |

**Specific Constraints:**

1. Define at top of `app.rs`:
   ```rust
   const BLOCKED_PATTERNS: &[&str] = &[
       "rm -rf /", "mkfs", "dd if=", ":(){", "chmod -R 777 /",
       "shutdown", "reboot", "halt", "init 0", "init 6",
   ];
   ```
2. Before executing any command, check if the command string contains ANY blocked pattern (case-insensitive substring match).
3. If blocked: return `"Command blocked by safety filter: {cmd}"`. Do NOT execute.
4. Also block any command containing `sudo`.
5. Add comment: `// Best-effort safety filter — NOT a security boundary`.
6. Add the blocklist check BEFORE `spawn_blocking`, not inside it.

---

### B3_T1 — conversation_sliding_window

| Field | Value |
|---|---|
| **File(s)** | `app.rs` |
| **Inputs** | `conversation_messages()` |
| **Outputs** | Modified `conversation_messages()` returns at most `MAX_CONTEXT_MESSAGES` messages |
| **Dependencies** | None |

**Specific Constraints:**

1. Add `const MAX_CONTEXT_MESSAGES: usize = 50;` at top of `app.rs`.
2. In `conversation_messages()`: after building the full `Vec<Message>`, if `msgs.len() > MAX_CONTEXT_MESSAGES + 1` (+1 for system prompt), truncate.
3. Always keep `msgs[0]` (system prompt). Take the LAST `MAX_CONTEXT_MESSAGES` from the rest.
4. When truncation occurs, insert a synthetic message at index 1: `role: "system"`, `content: "[Earlier messages truncated. {N} messages omitted.]"`.
5. Do NOT modify `self.messages`. The full history stays in memory for UI scrollback.
6. Only the `Vec` returned for API calls is truncated.

---

### B3_T2 — token_count_estimation

| Field | Value |
|---|---|
| **File(s)** | `app.rs` |
| **Inputs** | `conversation_messages()` output |
| **Outputs** | New fn `estimate_tokens(text: &str) -> usize`, new const `MAX_CONTEXT_TOKENS` |
| **Dependencies** | `B3_T1` |

**Specific Constraints:**

1. Implement: `fn estimate_tokens(text: &str) -> usize { text.split_whitespace().count() * 4 / 3 }` — approximates ~1.33 tokens per word.
2. Do NOT add a tokenizer crate.
3. Add `const MAX_CONTEXT_TOKENS: usize = 6000;` (conservative for 8k context window).
4. In `conversation_messages()`, after the sliding window, sum estimated tokens across all messages.
5. If total exceeds `MAX_CONTEXT_TOKENS`, drop messages from the front (after system prompt) until under limit.
6. This is a secondary guard — the sliding window is primary.

---

### B3_T3 — scroll_offset_bounds_clamping

| Field | Value |
|---|---|
| **File(s)** | `main.rs`, `ui.rs` |
| **Inputs** | `scroll_offset: u16` |
| **Outputs** | Scroll offset clamped to valid range |
| **Dependencies** | None |

**Specific Constraints:**

1. In `ui.rs` `draw_chat()`: the line `let skip = lines.len().saturating_sub(visible).saturating_sub(app.scroll_offset as usize);` already handles overflow via `saturating_sub` — if `scroll_offset` is absurdly large, `skip` becomes 0, showing the top of conversation.
2. Add a comment above that line: `// scroll_offset is clamped implicitly: saturating_sub prevents underflow, showing top of chat at max scroll`.
3. In `main.rs`, cap `scroll_offset` on Up key: `app.scroll_offset = app.scroll_offset.saturating_add(3).min(u16::MAX / 2);` — prevents overflow on repeated presses.
4. That's it. 2-line change.

---

### R1_T1 — api_retry_with_backoff

| Field | Value |
|---|---|
| **File(s)** | `nim.rs` |
| **Inputs** | `NimClient::chat()`, `NimClient::list_models()` |
| **Outputs** | Both methods retry on transient failures |
| **Dependencies** | None |

**Specific Constraints:**

1. Retry on: HTTP 429, 500, 502, 503, 504, and `reqwest` connection errors.
2. Do NOT retry on: 400, 401, 403, 404 — permanent failures.
3. Max retries: 3. Backoff: 1s, 2s, 4s (exponential, base 2).
4. Use `tokio::time::sleep(Duration::from_secs(delay))` between retries.
5. If all retries exhausted, return the LAST error, not the first.
6. Implement as a private helper in `nim.rs`:
   ```rust
   async fn with_retry<F, Fut, T>(f: F) -> Result<T, String>
   where F: Fn() -> Fut, Fut: std::future::Future<Output = Result<T, RetryableError>>
   ```
7. Do NOT add a retry crate. Hand-roll the loop. ~15 lines.

---

### R1_T2 — tool_argument_parse_validation

| Field | Value |
|---|---|
| **File(s)** | `app.rs` |
| **Inputs** | `handle_tool_calls()` |
| **Outputs** | Tool argument parsing validates required fields before execution |
| **Dependencies** | None |

**Specific Constraints:**

1. Currently `serde_json::from_str(&tc.function.arguments).unwrap_or_default()` silently produces `null` on malformed JSON.
2. Replace with: if `from_str` fails, push error message `"Malformed tool arguments for {name}: {raw_args}"` and skip this tool call.
3. Validation per tool:
   - `read_file`: `path` must be a non-empty string. Error: `"read_file requires a non-empty 'path' argument"`.
   - `write_file`: `path` AND `content` must be strings. Error: `"write_file requires 'path' and 'content' arguments"`.
   - `run_command`: `command` must be a non-empty string. Error: `"run_command requires a non-empty 'command' argument"`.
   - `list_directory`: `path` defaults to `"."` if missing — current behavior is correct, keep it.
4. Extract into: `fn validate_tool_args(name: &str, args: &serde_json::Value) -> Result<(), String>`.

---

### R1_T3 — graceful_degradation_on_network_failure

| Field | Value |
|---|---|
| **File(s)** | `app.rs` |
| **Inputs** | `send_message()`, `fetch_models()` |
| **Outputs** | Network errors handled gracefully; user input preserved on failure |
| **Dependencies** | None |

**Specific Constraints:**

1. If `chat()` returns an error containing `"dns"`, `"connect"`, `"timeout"`, or `"network"` (case-insensitive): push `"Network error — check your internet connection. Your message has been preserved."`.
2. On network error in `send_message()`: do NOT clear the user's input. Save it before clearing, restore on error:
   ```rust
   let saved_input = self.input.clone();
   self.input.clear();
   // ... on error:
   self.input = saved_input;
   self.cursor_pos = self.input.len();
   ```
3. In `fetch_models()` on error: set status to the error AND push a system message so the user sees it in chat history.

---

### R1_T4 — empty_choices_array_handling

| Field | Value |
|---|---|
| **File(s)** | `nim.rs` |
| **Inputs** | `chat()` response parsing |
| **Outputs** | Better error messages for empty/malformed API responses |
| **Dependencies** | None |

**Specific Constraints:**

1. Currently: `chat_resp.choices.into_iter().next().ok_or("No response")?` — vague.
2. Change to: `"API returned empty response (no choices). Model may be overloaded. Try again."`.
3. Also handle: choices exists but `message.content` is `None` AND `message.tool_calls` is `None`/empty → return `"API returned empty message with no tool calls"`.
4. These are distinct from network errors — they indicate API-side issues.

---

### O1_T1 — add_tracing_crate_and_file_appender

| Field | Value |
|---|---|
| **File(s)** | `Cargo.toml`, `main.rs` |
| **Inputs** | None |
| **Outputs** | Tracing subscriber initialized in `main()` before app creation; logs to `nim-tui.log` |
| **Dependencies** | None |

**Specific Constraints:**

1. Add to `Cargo.toml`: `tracing = "0.1"`, `tracing-subscriber = { version = "0.3", features = ["env-filter"] }`, `tracing-appender = "0.2"`.
2. In `main()`, before `App::new()`, initialize tracing with a file appender.
3. Log file: `nim-tui.log` in the current working directory.
4. Default level: `info`. Controllable via `RUST_LOG` env var.
5. Do NOT log to stdout/stderr — it will corrupt the TUI. File only.
6. Add `use tracing::{info, warn, error, debug};` to every source file that will use logging.

---

### O1_T2 — instrument_api_calls

| Field | Value |
|---|---|
| **File(s)** | `nim.rs` |
| **Inputs** | `NimClient::chat()`, `NimClient::list_models()` |
| **Outputs** | Both methods emit tracing spans and events |
| **Dependencies** | `O1_T1` |

**Specific Constraints:**

1. Add `#[tracing::instrument(skip(self, messages))]` to `chat()`.
2. Add `#[tracing::instrument(skip(self))]` to `list_models()`.
3. Log at `info`: model name, message count, `tools_enabled` on entry.
4. Log at `info`: response status code, content length, tool_call count on success.
5. Log at `error`: full error string on failure.
6. Log at `debug`: full request body (noisy, debug-only).

---

### O1_T3 — instrument_tool_executions

| Field | Value |
|---|---|
| **File(s)** | `app.rs` |
| **Inputs** | `handle_tool_calls()` |
| **Outputs** | Each tool call emits tracing events |
| **Dependencies** | `O1_T1` |

**Specific Constraints:**

1. Log at `info`: tool name, arguments (truncated to 200 chars) on entry.
2. Log at `info`: tool result (truncated to 500 chars) on completion.
3. Log at `error`: tool failures, timeouts, blocked commands.
4. Log at `warn`: user-skipped tools (from confirmation).
5. Use `tracing::info_span!("tool_call", name = %name)` per tool.
6. UTF-8-safe truncation: `s.char_indices().nth(max).map_or(s, |(i, _)| &s[..i])`.

---

### O1_T4 — log_mode_transitions_and_commands

| Field | Value |
|---|---|
| **File(s)** | `commands.rs`, `main.rs` |
| **Inputs** | `handle_command()`, mode cycle in event loop |
| **Outputs** | Mode transitions and commands emit log events |
| **Dependencies** | `O1_T1` |

**Specific Constraints:**

1. In `handle_command()`: `info!(command = %cmd, "command executed");` for every known command.
2. For unknown commands: `warn!(command = %cmd, "unknown command attempted");`.
3. In `main.rs` Tab handler: `info!(from = %old_label, to = %new_label, "mode transition");` — capture old mode label before cycling.
4. On quit: `info!("application exit");`.
5. Do NOT log user message content at `info` level — only at `debug` (privacy).

---

### TS_T1 — unit_test_wrap_text

| Field | Value |
|---|---|
| **File(s)** | `ui.rs` |
| **Inputs** | `wrap_text()` function |
| **Outputs** | `#[cfg(test)] mod tests` in `ui.rs` |
| **Dependencies** | None |

**Specific Constraints:**

1. Make `wrap_text` `pub(crate)` so it's testable.
2. Exact test cases (ALL required):
   - Empty string → `vec![""]`
   - Single word shorter than width → `vec![word]`
   - Single word longer than width → `vec![word]` (no mid-word break)
   - Two words that fit → `vec!["word1 word2"]`
   - Two words that don't fit → `vec!["word1", "word2"]`
   - Width = 0 → `vec![original_text]`
   - Width = 1 → each word on its own line
   - Text with multiple spaces → spaces collapsed (document as known behavior)
   - Text with leading spaces → leading spaces LOST (document as known limitation)
   - Long paragraph → correctly wraps at word boundaries

---

### TS_T2 — unit_test_mode_cycle

| Field | Value |
|---|---|
| **File(s)** | `app.rs` |
| **Inputs** | `Mode` enum |
| **Outputs** | `#[cfg(test)] mod tests` in `app.rs` |
| **Dependencies** | None |

**Specific Constraints:**

1. Test: `Chat.cycle() == Plan`
2. Test: `Plan.cycle() == Build`
3. Test: `Build.cycle() == Chat`
4. Test: Full cycle returns to start: `Chat.cycle().cycle().cycle() == Chat`
5. Test: Each mode has a non-empty `label()`
6. Test: Only `Build` has `tools_enabled() == true`
7. Test: `Chat` and `Plan` have `tools_enabled() == false`
8. Test: Each mode has a non-empty `system_prompt()`
9. Test: All three `system_prompt()` values are distinct

---

### TS_T3 — unit_test_mode_system_prompt

| Field | Value |
|---|---|
| **File(s)** | `app.rs` |
| **Inputs** | `Mode::system_prompt()` |
| **Outputs** | Additional tests in `app.rs` `#[cfg(test)]` module |
| **Dependencies** | `TS_T2` |

**Specific Constraints:**

1. Test: Build mode `system_prompt()` contains `"tool"` (case-insensitive).
2. Test: Plan mode `system_prompt()` contains `"plan"` (case-insensitive).
3. Test: Plan mode `system_prompt()` contains `"NOT"` or `"Do not"` — must instruct not to execute.
4. Test: Chat mode `system_prompt()` does NOT contain `"tool"`.
5. These are contract tests — if someone changes prompts, these catch regressions.

---

### TS_T4 — unit_test_conversation_messages_filtering

| Field | Value |
|---|---|
| **File(s)** | `app.rs` |
| **Inputs** | `App::conversation_messages()` |
| **Outputs** | Tests for message filtering logic |
| **Dependencies** | `TS_T2` |

**Specific Constraints:**

1. Test: Fresh app → `conversation_messages()` returns only system prompt.
2. Test: After `push_msg("user", "hi")` → contains system + user message.
3. Test: `push_msg("system", ...)` messages are NOT included (they're UI-only).
4. Test: `push_msg("tool", ...)` messages are NOT included.
5. Test: `push_msg("error", ...)` messages are NOT included.
6. Test: Messages preserve insertion order.
7. Note: `App::new()` requires an API key string. Use `"test-key"` in tests.

---

### TS_T5 — unit_test_handle_command_dispatch

| Field | Value |
|---|---|
| **File(s)** | `commands.rs` |
| **Inputs** | `handle_command()` |
| **Outputs** | Tests for command dispatch |
| **Dependencies** | `TS_T2` |

**Specific Constraints:**

1. Test: `/help` pushes a system message containing "/help".
2. Test: `/clear` empties `app.messages` (except the "Context cleared" message).
3. Test: `/model` pushes a system message containing the current model name.
4. Test: `/mode` cycles the mode.
5. Test: `/quit` sets `app.should_quit = true`.
6. Test: `/unknown` pushes an error message containing "Unknown command".
7. Test: Input without `/` prefix returns `CmdResult::NotACommand`.
8. For each test: set `app.input` to the command string, call `handle_command(&mut app).await`, assert.

---

### TS_T6 — unit_test_tool_argument_parsing_edge_cases

| Field | Value |
|---|---|
| **File(s)** | `app.rs` |
| **Inputs** | `validate_tool_args()` (from R1_T2) |
| **Outputs** | Tests for argument validation |
| **Dependencies** | `R1_T2` |

**Specific Constraints:**

1. Test: Valid `read_file` args → `Ok(())`.
2. Test: `read_file` with empty path → `Err(...)`.
3. Test: `read_file` with missing path key → `Err(...)`.
4. Test: `write_file` with both args → `Ok(())`.
5. Test: `write_file` missing content → `Err(...)`.
6. Test: `run_command` with empty string → `Err(...)`.
7. Test: `list_directory` with missing path → `Ok(())` (defaults to ".").
8. Test: Completely invalid JSON object (e.g., `{}`) for each tool.

---

### P1_T1 — config_file_struct_and_loader

| Field | Value |
|---|---|
| **File(s)** | New file `src/config.rs`, `main.rs`, `Cargo.toml` |
| **Inputs** | None |
| **Outputs** | `Config` struct, `load_config()` function, `mod config;` in `main.rs` |
| **Dependencies** | None |

**Specific Constraints:**

1. Config file location: `~/.config/nim-tui/config.toml`. Use `dirs` crate for home directory.
2. Add `dirs = "5"` and `toml = "0.8"` to `Cargo.toml`.
3. `Config` struct fields:
   ```rust
   pub struct Config {
       pub api_key: Option<String>,
       pub default_model: Option<String>,
       pub tool_timeout_secs: Option<u64>,
       pub max_context_messages: Option<usize>,
   }
   ```
4. `load_config()` → `Config`. If file doesn't exist, return `Config` with all `None`. Do NOT create the file.
5. If file exists but is malformed TOML, print warning to stderr (before TUI starts) and return defaults.
6. Implement `Default` for `Config`.

---

### P1_T2 — session_save_and_restore

| Field | Value |
|---|---|
| **File(s)** | `app.rs`, `commands.rs` |
| **Inputs** | `App::messages`, `serde_json` |
| **Outputs** | New commands `/save` and `/load`, session file at `~/.local/share/nim-tui/session.json` |
| **Dependencies** | `P1_T1` |

**Specific Constraints:**

1. `/save` serializes `app.messages` to JSON and writes to `~/.local/share/nim-tui/session.json`.
2. `/load` deserializes from that file and replaces `app.messages`.
3. Derive `Serialize, Deserialize` on `ChatEntry`.
4. On `/save` success: push system message `"Session saved ({N} messages)"`.
5. On `/save` failure: push error message with the IO error.
6. On `/load` with no file: push system message `"No saved session found"`.
7. On `/load` with corrupt file: push error message, do NOT clear current messages.
8. Create parent directories if they don't exist.
9. Add both commands to `/help` output.

---

### P1_T3 — api_key_from_config_file_fallback

| Field | Value |
|---|---|
| **File(s)** | `main.rs` |
| **Inputs** | `Config` from `P1_T1` |
| **Outputs** | API key resolution: env var → config file → exit with error |
| **Dependencies** | `P1_T1` |

**Specific Constraints:**

1. Resolution order: `NVIDIA_API_KEY` env var first, then `config.api_key`, then exit.
2. If using config file key, do NOT print it to stderr.
3. Error message on missing key: `"Set NVIDIA_API_KEY env var or add api_key to ~/.config/nim-tui/config.toml"`.
4. Also apply `config.default_model` to `App::new()` if present.

---

### S1_T1 — enable_sse_streaming_response

| Field | Value |
|---|---|
| **File(s)** | `nim.rs` |
| **Inputs** | `reqwest::Response`, `futures::StreamExt` |
| **Outputs** | New method `NimClient::chat_stream()` returning a stream of tokens |
| **Dependencies** | None |

**Specific Constraints:**

1. Add a new method `chat_stream()` — do NOT modify existing `chat()`. Both must coexist.
2. Set `stream: true` in the request body.
3. Use `resp.bytes_stream()` to get the SSE stream.
4. Parse each SSE chunk: lines starting with `data: `, JSON-decode the delta.
5. Return type: `impl Stream<Item = Result<String, String>>` where each `String` is a token/chunk.
6. Handle `data: [DONE]` as stream termination.
7. This finally uses the `futures` crate that's already in `Cargo.toml`.

---

### S1_T2 — incremental_token_render

| Field | Value |
|---|---|
| **File(s)** | `app.rs`, `main.rs` |
| **Inputs** | `chat_stream()` from `S1_T1` |
| **Outputs** | Tokens appear in the chat area as they arrive |
| **Dependencies** | `S1_T1`, `B1_T1` |

**Specific Constraints:**

1. When streaming is active, create a `ChatEntry` with role `"assistant"` and empty content.
2. As each token arrives via the channel, append it to the last assistant message's content.
3. The UI re-renders every 50ms (existing poll interval), so tokens will appear progressively.
4. On stream completion: finalize the message (no special action needed, it's already in `messages`).
5. On stream error mid-way: append `"\n[Stream interrupted: {error}]"` to the partial message.
6. `loading` should remain `true` during streaming but the status should show `"Streaming..."` not `"Thinking..."`.

---

### S1_T3 — remove_unused_futures_or_use_it

| Field | Value |
|---|---|
| **File(s)** | `Cargo.toml` |
| **Inputs** | None |
| **Outputs** | `futures` crate either used (by S1_T1) or removed |
| **Dependencies** | `S1_T1` |

**Specific Constraints:**

1. If `S1_T1` is implemented: `futures` is now used. No action needed. Verify with `grep -r "futures" src/`.
2. If `S1_T1` is NOT implemented: remove `futures = "0.3"` from `Cargo.toml` to eliminate dead dependency.
3. Run `cargo check` after the change to verify no compile errors.

---

### IH_T1 — cursor_pos_unicode_safety

| Field | Value |
|---|---|
| **File(s)** | `main.rs` |
| **Inputs** | `app.input`, `app.cursor_pos` |
| **Outputs** | Cursor operations work on char boundaries, not byte offsets |
| **Dependencies** | None |

**Specific Constraints:**

1. Currently `app.input.insert(app.cursor_pos, c)` and `app.input.remove(app.cursor_pos)` use byte indices. Multi-byte UTF-8 chars (emoji, CJK) will panic on non-boundary positions.
2. Replace `cursor_pos` semantics: it now tracks CHARACTER index, not byte index.
3. Helper to convert char index to byte index: `fn char_to_byte(s: &str, char_idx: usize) -> usize { s.char_indices().nth(char_idx).map_or(s.len(), |(i, _)| i) }`.
4. On `Char(c)`: `let byte_pos = char_to_byte(&app.input, app.cursor_pos); app.input.insert(byte_pos, c); app.cursor_pos += 1;`.
5. On `Backspace`: `let byte_pos = char_to_byte(&app.input, app.cursor_pos - 1); app.input.remove(byte_pos); app.cursor_pos -= 1;`.
6. On `Right`: compare against `app.input.chars().count()` not `app.input.len()`.
7. In `ui.rs` `draw_input`: cursor x position must use `app.input[..byte_pos].width()` (from `unicode-width` crate) or just `app.cursor_pos as u16` if ASCII-only is acceptable for now.

---

### IH_T2 — input_length_limit

| Field | Value |
|---|---|
| **File(s)** | `main.rs` |
| **Inputs** | `app.input` |
| **Outputs** | Input capped at `MAX_INPUT_LENGTH` |
| **Dependencies** | None |

**Specific Constraints:**

1. Add `const MAX_INPUT_LENGTH: usize = 10_000;` in `main.rs`.
2. On `Char(c)`: before inserting, check `if app.input.len() >= MAX_INPUT_LENGTH { continue; }`.
3. Do NOT truncate existing input. Just refuse new characters.
4. Optionally: set `app.status = "Input limit reached"` when blocked.

---

### IH_T3 — multiline_input_support

| Field | Value |
|---|---|
| **File(s)** | `main.rs`, `ui.rs` |
| **Inputs** | Event loop, `draw_input()` |
| **Outputs** | Shift+Enter inserts newline; Enter sends |
| **Dependencies** | None |

**Specific Constraints:**

1. `KeyCode::Enter` with `KeyModifiers::SHIFT` → insert `'\n'` at cursor position.
2. `KeyCode::Enter` without Shift → send message (existing behavior).
3. In `draw_input()`: the input `Paragraph` already has `Wrap` — but the input area is `Constraint::Length(3)` (1 line + 2 border). Change to `Constraint::Min(3)` with a max of 6 lines to accommodate multiline.
4. Cursor Y position must account for line number within the input.
5. This is a nice-to-have. If it complicates the layout significantly, defer it and document as a TODO.

---

### UI_T1 — wrap_text_preserves_leading_whitespace

| Field | Value |
|---|---|
| **File(s)** | `ui.rs` |
| **Inputs** | `wrap_text()` |
| **Outputs** | Modified `wrap_text()` preserves leading whitespace on first line |
| **Dependencies** | None |

**Specific Constraints:**

1. Currently `split_whitespace()` strips all leading/trailing whitespace.
2. Fix: detect leading whitespace with `let indent = text.len() - text.trim_start().len();`. Capture `let prefix = &text[..indent];`.
3. Prepend `prefix` to the first output line only.
4. Subsequent wrapped lines get NO indent (they're continuations).
5. This preserves the visual indent for code blocks and tool output.

---

### UI_T2 — model_picker_scroll_overflow

| Field | Value |
|---|---|
| **File(s)** | `ui.rs` |
| **Inputs** | `draw_model_picker()`, `app.models`, `app.model_picker_index` |
| **Outputs** | Model picker scrolls when list exceeds popup height |
| **Dependencies** | None |

**Specific Constraints:**

1. Currently all models are rendered as `ListItem`s. If there are 100 models and the popup is 20 lines tall, only the first 20 are visible.
2. Calculate `visible_height = h - 2` (subtract borders).
3. Calculate `scroll_start`: if `model_picker_index >= visible_height`, set `scroll_start = model_picker_index - visible_height + 1`.
4. Slice the items: `items[scroll_start..scroll_start + visible_height]`.
5. Alternatively, use ratatui's `List` widget with `.offset()` — check if it supports this. If not, slice manually.

---

### UI_T3 — empty_model_list_picker_guard

| Field | Value |
|---|---|
| **File(s)** | `commands.rs` |
| **Inputs** | `/models` command handler |
| **Outputs** | Guard against opening picker with empty model list |
| **Dependencies** | None |

**Specific Constraints:**

1. Currently: if `fetch_models()` fails, `app.models` stays empty, and the `if !app.models.is_empty()` guard prevents opening. This is correct.
2. BUT: if `fetch_models()` succeeds with an empty list (API returns `{ "data": [] }`), `app.models` is empty and picker doesn't open, but no message is shown.
3. Add: after `fetch_models()`, if `app.models.is_empty()`, push system message `"No models available from API"`.
4. One-line addition.

---

### TL_T1 — tool_result_uses_tool_role_not_user

| Field | Value |
|---|---|
| **File(s)** | `app.rs` |
| **Inputs** | `handle_tool_calls()` |
| **Outputs** | Tool results sent to API with `role: "tool"` instead of `role: "user"` |
| **Dependencies** | None |

**Specific Constraints:**

1. Currently tool results are fed back as: `Message { role: "user".into(), content: format!("Tool ...") }`. This is semantically wrong.
2. The NIM API (OpenAI-compatible) expects `role: "tool"` with a `tool_call_id` field.
3. Add `tool_call_id: Option<String>` to the `Message` struct in `nim.rs`. Mark it `#[serde(skip_serializing_if = "Option::is_none")]`.
4. Add `id: Option<String>` to `ToolCall` struct (the API returns this).
5. When feeding results back: `Message { role: "tool".into(), content: result, tool_call_id: Some(tc.id.clone()) }`.
6. If the NIM API doesn't support `role: "tool"`, fall back to `"user"` — test this empirically.

---

### TL_T2 — recursive_tool_call_depth_limit

| Field | Value |
|---|---|
| **File(s)** | `app.rs` |
| **Inputs** | `handle_tool_calls()` |
| **Outputs** | Tool call recursion capped at `MAX_TOOL_DEPTH` |
| **Dependencies** | None |

**Specific Constraints:**

1. Currently: after feeding a tool result back to the model, if the model responds with MORE tool calls, they are NOT handled (the second `client.chat()` call ignores returned tool_calls via `_`).
2. To support multi-step agentic behavior: handle recursive tool calls up to a depth limit.
3. Add `const MAX_TOOL_DEPTH: usize = 5;` at top of `app.rs`.
4. Add a `depth: usize` parameter to `handle_tool_calls` (or use a loop counter).
5. If depth exceeds limit: push system message `"Tool call depth limit ({MAX_TOOL_DEPTH}) reached. Stopping."` and return.
6. On each recursive call, increment depth.

---

### TL_T3 — read_file_size_limit

| Field | Value |
|---|---|
| **File(s)** | `app.rs` |
| **Inputs** | `read_file` tool handler |
| **Outputs** | Files larger than `MAX_READ_SIZE` are rejected |
| **Dependencies** | None |

**Specific Constraints:**

1. Add `const MAX_READ_SIZE: u64 = 1_048_576;` (1 MB) at top of `app.rs`.
2. Before reading: check file size with `std::fs::metadata(path)?.len()`.
3. If size exceeds limit: return `"File too large ({size} bytes, max {MAX_READ_SIZE}). Use run_command with head/tail instead."`.
4. This prevents the model from accidentally reading a 2GB log file into memory.

---

### TL_T4 — list_directory_sorted_output

| Field | Value |
|---|---|
| **File(s)** | `app.rs` |
| **Inputs** | `list_directory` tool handler |
| **Outputs** | Directory entries returned in sorted order |
| **Dependencies** | None |

**Specific Constraints:**

1. Currently: `entries.filter_map(|e| e.ok()).map(|e| e.file_name()...).collect::<Vec<_>>().join("\n")`.
2. Add `.sorted()` — wait, no external crate. Just collect into a `Vec`, call `.sort()`, then `.join("\n")`.
3. Sort is alphabetical, case-sensitive (default Rust string sort). This is fine.
4. Two-line change: add `let mut names = ...; names.sort();`.

---

### TL_T5 — write_file_path_traversal_guard

| Field | Value |
|---|---|
| **File(s)** | `app.rs` |
| **Inputs** | `write_file` tool handler |
| **Outputs** | Paths outside current working directory are blocked |
| **Dependencies** | None |

**Specific Constraints:**

1. Resolve the path with `std::fs::canonicalize` (for existing parent) or `std::path::Path::new(path).components()` check.
2. Check that the resolved path starts with `std::env::current_dir()`.
3. If outside CWD: return `"write_file blocked: path {path} is outside the working directory"`.
4. Also block absolute paths that don't start with CWD: `/etc/passwd`, `/root/.ssh/`, etc.
5. Allow relative paths that stay within CWD (e.g., `src/main.rs` is fine, `../../etc/passwd` is not).
6. Add comment: `// Path traversal guard — prevents writes outside project directory`.

---

### CS_T1 — unknown_command_arg_passthrough

| Field | Value |
|---|---|
| **File(s)** | `commands.rs` |
| **Inputs** | `handle_command()` |
| **Outputs** | `_arg` variable is either used or removed |
| **Dependencies** | None |

**Specific Constraints:**

1. Currently `let _arg = parts.get(1).unwrap_or(&"");` — the underscore prefix means it's intentionally unused.
2. Either: remove it entirely (no commands currently take arguments), OR rename to `arg` and use it for future commands.
3. If removing: delete the line. If keeping: add a comment `// Reserved for future commands that accept arguments`.
4. One-line change.

---

### CS_T2 — cmd_result_not_a_command_dead_code_removal

| Field | Value |
|---|---|
| **File(s)** | `commands.rs`, `main.rs` |
| **Inputs** | `CmdResult` enum |
| **Outputs** | Dead code removed or properly used |
| **Dependencies** | None |

**Specific Constraints:**

1. `CmdResult::NotACommand` is returned but never matched against. In `main.rs`: `if let CmdResult::Handled = handle_command(&mut app).await {}` — the `NotACommand` case is silently ignored.
2. Since `handle_command` is only called when `app.input.starts_with('/')`, `NotACommand` can never actually be returned in practice.
3. Options: (a) Remove `NotACommand` variant and the early-return check in `handle_command`, OR (b) remove the `starts_with('/')` check in `main.rs` and let `handle_command` decide.
4. Choose option (a): remove `NotACommand`, remove the `if !input.starts_with('/')` guard in `handle_command`. The caller already guarantees the prefix.
5. Simplify `CmdResult` to just `Handled` or remove the enum entirely and return `()`.

---

### SEC_T1 — build_mode_warning_on_entry

| Field | Value |
|---|---|
| **File(s)** | `main.rs` or `app.rs` |
| **Inputs** | Mode cycle logic |
| **Outputs** | Warning message when entering Build mode |
| **Dependencies** | None |

**Specific Constraints:**

1. When mode cycles TO `Mode::Build`, push a system message: `"⚠ Build mode: tools can read/write files and execute shell commands in your working directory."`.
2. This fires on Tab AND on `/mode` command.
3. Only show the warning on ENTRY to Build mode, not every cycle through it. Since cycle is `Chat→Plan→Build→Chat`, it naturally only enters Build once per full cycle. No dedup needed.
4. In `main.rs` Tab handler: `if app.mode == Mode::Build { app.push_msg("system", "⚠ Build mode..."); }` — check AFTER cycling.
5. Same logic in `/mode` command handler in `commands.rs`.

---

### SEC_T2 — path_allowlist_for_file_tools

| Field | Value |
|---|---|
| **File(s)** | `app.rs` |
| **Inputs** | `read_file`, `write_file`, `list_directory` tool handlers |
| **Outputs** | File tools restricted to CWD subtree |
| **Dependencies** | `TL_T5` (shares the path validation logic) |

**Specific Constraints:**

1. Apply the same CWD check from `TL_T5` to `read_file` and `list_directory` — not just `write_file`.
2. Extract into a shared helper: `fn validate_path(path: &str) -> Result<std::path::PathBuf, String>`.
3. The helper resolves the path, checks it's within CWD, and returns the canonical path.
4. All three file tools call `validate_path()` before any filesystem operation.
5. `run_command` is NOT restricted by path (it's a shell — the command itself determines scope). It's covered by `B2_T4` blocklist instead.

---

## Dependency Graph (Execution Order)

```
Phase 0 — No dependencies (can all run in parallel):
  B1_T4, B2_T1, B2_T4, B3_T1, B3_T3, R1_T1, R1_T2, R1_T3, R1_T4,
  O1_T1, TS_T1, TS_T2, IH_T1, IH_T2, IH_T3, UI_T1, UI_T2, UI_T3,
  TL_T1, TL_T2, TL_T3, TL_T4, TL_T5, CS_T1, CS_T2, SEC_T1, P1_T1

Phase 1 — Depends on Phase 0:
  B1_T1 (needs nothing but is foundation for B1_T2)
  B2_T2 (needs B2_T1)
  B3_T2 (needs B3_T1)
  O1_T2 (needs O1_T1)
  O1_T3 (needs O1_T1)
  O1_T4 (needs O1_T1)
  TS_T3 (needs TS_T2)
  TS_T4 (needs TS_T2)
  TS_T5 (needs TS_T2)
  P1_T3 (needs P1_T1)
  SEC_T2 (needs TL_T5)

Phase 2 — Depends on Phase 1:
  B1_T2 (needs B1_T1)
  B2_T3 (needs B2_T2)
  P1_T2 (needs P1_T1)
  S1_T1 (no dep but logically after core is stable)
  TS_T6 (needs R1_T2)

Phase 3 — Depends on Phase 2:
  B1_T3 (needs B1_T1 + B1_T2)
  S1_T2 (needs S1_T1 + B1_T1)
  S1_T3 (needs S1_T1)
```

---

**Total: 42 tasks. Zero ambiguity. Ship it.**
