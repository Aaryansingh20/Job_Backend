use serde::{Deserialize, Serialize};

pub const MAX_RESUME_CHARS: usize = 20_000;
pub const MAX_JOB_DESC_CHARS: usize = 20_000;
pub const MAX_MESSAGE_CHARS: usize = 4_000;
pub const MAX_CHAT_MESSAGES: usize = 20;
pub const MAX_UPLOAD_BYTES: usize = 8 * 1024 * 1024; // 8 MB hard limit

#[derive(Clone, Copy, Debug, Serialize, Deserialize, PartialEq, Eq, Default)]
#[serde(rename_all = "lowercase")]
pub enum LlmProvider {
    #[default]
    Gemini,
    Groq,
    Openrouter,
    Xai,
}

#[derive(Clone, Debug, Serialize)]
pub struct ProviderInfo {
    pub id: LlmProvider,
    pub label: &'static str,
    pub model: String,
    pub available: bool,
}

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "lowercase")]
pub enum ChatRole {
    User,
    Assistant,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct ChatMessage {
    pub role: ChatRole,
    pub content: String,
}

#[derive(Clone, Debug, Deserialize)]
pub struct TailorRequest {
    #[serde(default)]
    pub provider: LlmProvider,
    pub resume_text: String,
    pub job_description: String,
    #[serde(default)]
    pub messages: Vec<ChatMessage>,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct TailorResponse {
    pub provider_used: String,
    pub reply: String,
    pub fit_verdict: String,
    pub fit_reasoning: String,
    pub matched_skills: Vec<String>,
    pub missing_skills: Vec<String>,
    pub tailored_resume: String,
    pub cover_letter: String,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct StoredDocument {
    pub id: String,
    pub filename: String,
    pub detected_type: String,
    pub extracted_text: String,
    pub created_at: String,
}

#[derive(Clone, Debug, Serialize)]
pub struct RejectedUploadLog {
    pub timestamp: String,
    pub filename: String,
    pub detected_mime: String,
    pub size_bytes: usize,
    pub reason: String,
}
