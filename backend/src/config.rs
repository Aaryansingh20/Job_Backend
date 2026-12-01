use std::{env, fmt};

use crate::models::{LlmProvider, ProviderInfo};

#[derive(Clone)]
pub struct ProviderConfig {
    pub api_key: String,
    pub model: String,
    pub endpoint: &'static str,
}

impl fmt::Debug for ProviderConfig {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("ProviderConfig")
            .field("api_key", &"[REDACTED]")
            .field("model", &self.model)
            .field("endpoint", &self.endpoint)
            .finish()
    }
}

#[derive(Clone, Debug)]
pub struct AppConfig {
    pub host: String,
    pub port: u16,
    pub allowed_origin: String,
    pub request_timeout_secs: u64,
    pub gemini: Option<ProviderConfig>,
    pub groq: Option<ProviderConfig>,
    pub openrouter: Option<ProviderConfig>,
    pub xai: Option<ProviderConfig>,
}

fn load_provider(
    key_var: &str,
    model_var: &str,
    default_model: &str,
    endpoint: &'static str,
) -> Option<ProviderConfig> {
    let api_key = env::var(key_var).ok()?.trim().to_string();
    if api_key.is_empty() {
        return None;
    }
    let model = env::var(model_var)
        .ok()
        .map(|m| m.trim().to_string())
        .filter(|m| !m.is_empty())
        .unwrap_or_else(|| default_model.to_string());

    Some(ProviderConfig {
        api_key,
        model,
        endpoint,
    })
}

impl AppConfig {
    pub fn from_env() -> Result<Self, String> {
        let host = env::var("HOST").unwrap_or_else(|_| "127.0.0.1".to_string());
        let port = env::var("PORT")
            .unwrap_or_else(|_| "8080".to_string())
            .parse::<u16>()
            .map_err(|_| "PORT must be a valid u16 number".to_string())?;

        let allowed_origin =
            env::var("ALLOWED_ORIGIN").unwrap_or_else(|_| "http://localhost:3000".to_string());

        let request_timeout_secs = env::var("REQUEST_TIMEOUT_SECS")
            .unwrap_or_else(|_| "30".to_string())
            .parse::<u64>()
            .map_err(|_| "REQUEST_TIMEOUT_SECS must be a positive integer".to_string())?;

        let gemini = load_provider(
            "GEMINI_API_KEY",
            "GEMINI_MODEL",
            "gemini-3.5-flash-lite",
            "https://generativelanguage.googleapis.com/v1beta/openai/chat/completions",
        );
        let groq = load_provider(
            "GROQ_API_KEY",
            "GROQ_MODEL",
            "openai/gpt-oss-120b",
            "https://api.groq.com/openai/v1/chat/completions",
        );
        let openrouter = load_provider(
            "OPENROUTER_API_KEY",
            "OPENROUTER_MODEL",
            "google/gemma-4-26b-a4b-it:free",
            "https://openrouter.ai/api/v1/chat/completions",
        );
        let xai = load_provider(
            "XAI_API_KEY",
            "XAI_MODEL",
            "grok-3-mini",
            "https://api.x.ai/v1/chat/completions",
        );

        if gemini.is_none() && groq.is_none() && openrouter.is_none() && xai.is_none() {
            return Err(
                "At least one AI provider API key must be configured in .env (e.g., GEMINI_API_KEY or GROQ_API_KEY)"
                    .to_string(),
            );
        }

        Ok(Self {
            host,
            port,
            allowed_origin,
            request_timeout_secs,
            gemini,
            groq,
            openrouter,
            xai,
        })
    }

    pub fn get_provider(&self, provider: LlmProvider) -> Option<&ProviderConfig> {
        match provider {
            LlmProvider::Gemini => self.gemini.as_ref(),
            LlmProvider::Groq => self.groq.as_ref(),
            LlmProvider::Openrouter => self.openrouter.as_ref(),
            LlmProvider::Xai => self.xai.as_ref(),
        }
    }

    pub fn list_providers(&self) -> Vec<ProviderInfo> {
        vec![
            ProviderInfo {
                id: LlmProvider::Gemini,
                label: "Google Gemini (Free Tier)",
                model: self
                    .gemini
                    .as_ref()
                    .map(|p| p.model.clone())
                    .unwrap_or_else(|| "gemini-2.5-flash".to_string()),
                available: self.gemini.is_some(),
            },
            ProviderInfo {
                id: LlmProvider::Groq,
                label: "Groq Cloud (Fast Open Models)",
                model: self
                    .groq
                    .as_ref()
                    .map(|p| p.model.clone())
                    .unwrap_or_else(|| "openai/gpt-oss-120b".to_string()),
                available: self.groq.is_some(),
            },
            ProviderInfo {
                id: LlmProvider::Openrouter,
                label: "OpenRouter (Free Models)",
                model: self
                    .openrouter
                    .as_ref()
                    .map(|p| p.model.clone())
                    .unwrap_or_else(|| "google/gemma-4-26b-a4b-it:free".to_string()),
                available: self.openrouter.is_some(),
            },
            ProviderInfo {
                id: LlmProvider::Xai,
                label: "xAI Grok",
                model: self
                    .xai
                    .as_ref()
                    .map(|p| p.model.clone())
                    .unwrap_or_else(|| "grok-3-mini".to_string()),
                available: self.xai.is_some(),
            },
        ]
    }
}