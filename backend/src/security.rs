use crate::{
    error::AppError,
    models::{
        ChatMessage, LlmProvider, TailorRequest, MAX_CHAT_MESSAGES, MAX_JOB_DESC_CHARS,
        MAX_MESSAGE_CHARS, MAX_RESUME_CHARS,
    },
};

pub struct SanitizedInput {
    pub provider: LlmProvider,
    pub resume_text: String,
    pub job_description: String,
    pub messages: Vec<ChatMessage>,
}

fn clean_text(raw: &str, max_chars: usize, field_name: &str) -> Result<String, AppError> {
    let cleaned: String = raw
        .chars()
        .filter(|&c| c == '\n' || c == '\r' || c == '\t' || !c.is_control())
        .collect();

    let trimmed = cleaned.trim().to_string();

    if trimmed.is_empty() {
        return Err(AppError::BadRequest(format!(
            "{field_name} cannot be empty."
        )));
    }

    if trimmed.chars().count() > max_chars {
        return Err(AppError::BadRequest(format!(
            "{field_name} exceeds maximum allowed length of {max_chars} characters."
        )));
    }

    Ok(trimmed)
}

pub fn validate_and_sanitize(req: TailorRequest) -> Result<SanitizedInput, AppError> {
    let resume_text = clean_text(&req.resume_text, MAX_RESUME_CHARS, "resume_text")?;
    let job_description =
        clean_text(&req.job_description, MAX_JOB_DESC_CHARS, "job_description")?;

    if req.messages.len() > MAX_CHAT_MESSAGES {
        return Err(AppError::BadRequest(format!(
            "messages cannot exceed {MAX_CHAT_MESSAGES} entries."
        )));
    }

    let mut messages = Vec::with_capacity(req.messages.len());
    for msg in req.messages {
        let content = clean_text(&msg.content, MAX_MESSAGE_CHARS, "message content")?;
        messages.push(ChatMessage {
            role: msg.role,
            content,
        });
    }

    Ok(SanitizedInput {
        provider: req.provider,
        resume_text,
        job_description,
        messages,
    })
}

pub fn wrap_untrusted_resume(resume_text: &str) -> String {
    let safe = resume_text.replace("</candidate_resume>", "&lt;/candidate_resume&gt;");
    format!("<candidate_resume>\n{safe}\n</candidate_resume>")
}

pub fn wrap_untrusted_job(job_description: &str) -> String {
    let safe = job_description.replace("</job_description>", "&lt;/job_description&gt;");
    format!("<job_description>\n{safe}\n</job_description>")
}