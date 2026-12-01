use serde::{Deserialize, Serialize};

pub const MAX_RESUME_CHARS: usize = 20_000;
pub const MAX_JOB_DESC_CHARS: usize = 20_000;
pub const MAX_MESSAGE_CHARS: usize = 4_000;
pub const MAX_CHAT_MESSAGES: usize = 20;

#[derive(Clone, Copy, Debug, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "lowercase")]
pub enum LlmProvider {
    Gemini,
    Groq,
    Openrouter,
    Xai,
}

impl Default for LlmProvider {
    fn default() -> Self {
        Self::Gemini
    }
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