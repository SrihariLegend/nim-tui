use reqwest::Client;
use serde::{Deserialize, Serialize};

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

impl NimClient {
    pub fn new(api_key: String) -> Self {
        Self {
            client: Client::new(),
            api_key,
        }
    }

    pub async fn list_models(&self) -> Result<Vec<String>, String> {
        let resp = self
            .client
            .get(format!("{BASE_URL}/models"))
            .bearer_auth(&self.api_key)
            .send()
            .await
            .map_err(|e| e.to_string())?;

        let models: ModelsResponse = resp.json().await.map_err(|e| e.to_string())?;
        let mut ids: Vec<String> = models.data.into_iter().map(|m| m.id).collect();
        ids.sort();
        Ok(ids)
    }

    pub async fn chat(
        &self,
        model: &str,
        messages: &[Message],
        tools_enabled: bool,
    ) -> Result<(String, Vec<ToolCall>), String> {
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

        let chat_resp: ChatResponse = resp.json().await.map_err(|e| e.to_string())?;
        let choice = chat_resp.choices.into_iter().next().ok_or("No response")?;
        let content = choice.message.content.unwrap_or_default();
        let tool_calls = choice.message.tool_calls.unwrap_or_default();

        Ok((content, tool_calls))
    }
}
