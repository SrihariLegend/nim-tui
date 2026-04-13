use futures::StreamExt;
use reqwest::Client;
use serde::{Deserialize, Serialize};
use std::time::Duration;
use tracing::{debug, error, info};

const BASE_URL: &str = "https://integrate.api.nvidia.com/v1";

#[derive(Clone)]
pub struct NimClient {
    client: Client,
    api_key: String,
}

#[derive(Serialize, Clone, Debug)]
pub struct Message {
    pub role: String,
    pub content: String,
}

#[derive(Serialize)]
struct ChatRequest {
    model: String,
    messages: Vec<Message>,
    #[serde(skip_serializing_if = "Option::is_none")]
    tools: Option<Vec<Tool>>,
    stream: bool,
}

#[derive(Serialize)]
struct Tool {
    r#type: String,
    function: ToolFunction,
}

#[derive(Serialize)]
struct ToolFunction {
    name: String,
    description: String,
    parameters: serde_json::Value,
}

#[derive(Deserialize, Debug)]
pub struct ChatResponse {
    #[serde(default)]
    pub choices: Vec<Choice>,
}

#[derive(Deserialize, Debug)]
pub struct Choice {
    pub message: ResponseMessage,
}

#[derive(Deserialize, Debug)]
pub struct ResponseMessage {
    pub content: Option<String>,
    pub tool_calls: Option<Vec<ToolCall>>,
}

#[derive(Deserialize, Debug)]
pub struct ToolCall {
    pub function: ToolCallFunction,
}

#[derive(Deserialize, Debug)]
pub struct ToolCallFunction {
    pub name: String,
    pub arguments: String,
}

#[derive(Deserialize)]
struct ModelsResponse {
    data: Vec<ModelInfo>,
}

#[derive(Deserialize, Clone)]
pub struct ModelInfo {
    pub id: String,
}

fn is_retryable(e: &str) -> bool {
    ["429", "500", "502", "503", "504", "connection", "timeout", "dns", "network"]
        .iter()
        .any(|s| e.contains(s))
}

async fn retry_with_backoff<F, Fut, T>(mut f: F) -> Result<T, String>
where
    F: FnMut() -> Fut,
    Fut: std::future::Future<Output = Result<T, String>>,
{
    let mut last_err = String::new();
    for i in 0..3u32 {
        match f().await {
            Ok(v) => return Ok(v),
            Err(e) if !is_retryable(&e) => return Err(e),
            Err(e) => {
                last_err = e;
                if i < 2 {
                    tokio::time::sleep(Duration::from_secs(1 << i)).await;
                }
            }
        }
    }
    Err(last_err)
}

impl NimClient {
    pub fn new(api_key: String) -> Self {
        Self {
            client: Client::new(),
            api_key,
        }
    }

    #[tracing::instrument(skip(self))]
    pub async fn list_models(&self) -> Result<Vec<String>, String> {
        retry_with_backoff(|| self.list_models_single()).await
    }

    async fn list_models_single(&self) -> Result<Vec<String>, String> {
        info!("listing models");
        let resp = self
            .client
            .get(format!("{BASE_URL}/models"))
            .bearer_auth(&self.api_key)
            .send()
            .await
            .map_err(|e| e.to_string())?;

        let status = resp.status();
        let models: ModelsResponse = resp.json().await.map_err(|e| e.to_string())?;
        let mut ids: Vec<String> = models.data.into_iter().map(|m| m.id).collect();
        ids.sort();
        info!(status = %status, count = ids.len(), "models listed");
        Ok(ids)
    }

    #[tracing::instrument(skip(self, messages))]
    pub async fn chat(
        &self,
        model: &str,
        messages: &[Message],
        tools_enabled: bool,
    ) -> Result<(String, Vec<ToolCall>), String> {
        retry_with_backoff(|| self.chat_single(model, messages, tools_enabled)).await
    }

    async fn chat_single(
        &self,
        model: &str,
        messages: &[Message],
        tools_enabled: bool,
    ) -> Result<(String, Vec<ToolCall>), String> {
        info!(model, message_count = messages.len(), tools_enabled, "chat request");
        let tools = if tools_enabled {
            Some(vec![
                Tool {
                    r#type: "function".into(),
                    function: ToolFunction {
                        name: "read_file".into(),
                        description: "Read contents of a file".into(),
                        parameters: serde_json::json!({
                            "type": "object",
                            "properties": {
                                "path": { "type": "string", "description": "File path to read" }
                            },
                            "required": ["path"]
                        }),
                    },
                },
                Tool {
                    r#type: "function".into(),
                    function: ToolFunction {
                        name: "write_file".into(),
                        description: "Write contents to a file".into(),
                        parameters: serde_json::json!({
                            "type": "object",
                            "properties": {
                                "path": { "type": "string", "description": "File path" },
                                "content": { "type": "string", "description": "File content" }
                            },
                            "required": ["path", "content"]
                        }),
                    },
                },
                Tool {
                    r#type: "function".into(),
                    function: ToolFunction {
                        name: "run_command".into(),
                        description: "Run a shell command".into(),
                        parameters: serde_json::json!({
                            "type": "object",
                            "properties": {
                                "command": { "type": "string", "description": "Shell command" }
                            },
                            "required": ["command"]
                        }),
                    },
                },
                Tool {
                    r#type: "function".into(),
                    function: ToolFunction {
                        name: "list_directory".into(),
                        description: "List files in a directory".into(),
                        parameters: serde_json::json!({
                            "type": "object",
                            "properties": {
                                "path": { "type": "string", "description": "Directory path" }
                            },
                            "required": ["path"]
                        }),
                    },
                },
            ])
        } else {
            None
        };

        let req = ChatRequest {
            model: model.to_string(),
            messages: messages.to_vec(),
            tools,
            stream: false,
        };

        debug!(model, message_count = messages.len(), "chat request body");

        let resp = self
            .client
            .post(format!("{BASE_URL}/chat/completions"))
            .bearer_auth(&self.api_key)
            .json(&req)
            .send()
            .await
            .map_err(|e| { error!(error = %e, "chat request failed"); e.to_string() })?;

        let status = resp.status();
        if !status.is_success() {
            let body = resp.text().await.unwrap_or_default();
            error!(status = %status, body = %body, "chat API error");
            return Err(format!("API error {status}: {body}"));
        }

        let chat_resp: ChatResponse = resp.json().await.map_err(|e| e.to_string())?;
        let choice = chat_resp.choices.into_iter().next().ok_or("Empty response from API (no choices)")?;
        let content = choice.message.content.unwrap_or_default();
        let tool_calls = choice.message.tool_calls.unwrap_or_default();

        info!(status = %status, content_len = content.len(), tool_call_count = tool_calls.len(), "chat response");
        Ok((content, tool_calls))
    }

    pub async fn chat_stream(
        &self,
        model: &str,
        messages: &[Message],
    ) -> Result<impl futures::Stream<Item = Result<String, String>>, String> {
        let req = serde_json::json!({
            "model": model,
            "messages": messages,
            "stream": true,
        });

        let resp = self
            .client
            .post(format!("{BASE_URL}/chat/completions"))
            .bearer_auth(&self.api_key)
            .json(&req)
            .send()
            .await
            .map_err(|e| e.to_string())?;

        let status = resp.status();
        if !status.is_success() {
            let body = resp.text().await.unwrap_or_default();
            return Err(format!("API error {status}: {body}"));
        }

        let stream = resp.bytes_stream().map(|chunk| -> Result<String, String> {
            let bytes = chunk.map_err(|e| e.to_string())?;
            let text = String::from_utf8_lossy(&bytes);
            let mut tokens = String::new();
            for line in text.lines() {
                let line = line.trim();
                if let Some(data) = line.strip_prefix("data: ") {
                    if data == "[DONE]" { break; }
                    if let Ok(val) = serde_json::from_str::<serde_json::Value>(data) {
                        if let Some(token) = val["choices"][0]["delta"]["content"].as_str() {
                            tokens.push_str(token);
                        }
                    }
                }
            }
            Ok(tokens)
        });

        Ok(stream)
    }
}
