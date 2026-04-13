use crate::nim::{Message, ToolCall};

pub struct ApiRequest {
    pub model: String,
    pub messages: Vec<Message>,
    pub tools_enabled: bool,
    pub cancel: tokio_util::sync::CancellationToken,
}

pub struct ApiResult {
    pub content: String,
    pub tool_calls: Vec<ToolCall>,
    pub error: Option<String>,
}

/// Streaming token events sent from the API worker to the event loop.
pub enum StreamToken {
    Token(String),
    Done,
    Error(String),
}
