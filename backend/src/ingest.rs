use std::io::{Cursor, Read};

use chrono::Utc;
use quick_xml::{events::Event, Reader};
use reqwest::Client;
use uuid::Uuid;
use zip::ZipArchive;

use crate::{
    config::ProviderConfig,
    error::AppError,
    llm::transcribe_image_text,
    models::{RejectedUploadLog, StoredDocument, MAX_RESUME_CHARS, MAX_UPLOAD_BYTES},
    storage::LocalStore,
};

fn sanitize_filename(raw: &str) -> String {
    let clean: String = raw
        .chars()
        .filter(|c| c.is_ascii_alphanumeric() || *c == '.' || *c == '-' || *c == '_')
        .take(100)
        .collect();
    if clean.is_empty() {
        "uploaded_file".to_string()
    } else {
        clean
    }
}

fn extract_docx_text(bytes: &[u8]) -> Result<String, AppError> {
    let cursor = Cursor::new(bytes);
    let mut archive = ZipArchive::new(cursor)
        .map_err(|_| AppError::BadRequest("Invalid or corrupted DOCX archive.".to_string()))?;

    let mut xml_file = archive.by_name("word/document.xml").map_err(|_| {
        AppError::BadRequest("DOCX file is missing word/document.xml content.".to_string())
    })?;

    let mut xml_content = String::new();
    xml_file
        .read_to_string(&mut xml_content)
        .map_err(|_| AppError::BadRequest("DOCX text is not valid UTF-8.".to_string()))?;

    let mut reader = Reader::from_str(&xml_content);
    reader.config_mut().trim_text(true);

    let mut out = String::new();
    let mut buf = Vec::new();

    loop {
        match reader.read_event_into(&mut buf) {
            Ok(Event::Text(e)) => {
                if let Ok(txt) = e.unescape() {
                    out.push_str(&txt);
                }
            }
            Ok(Event::End(e)) if e.name().as_ref() == b"w:p" => {
                out.push('\n');
            }
            Ok(Event::Eof) => break,
            Err(_) => {
                return Err(AppError::BadRequest(
                    "Failed to parse XML structure inside DOCX.".to_string(),
                ));
            }
            _ => {}
        }
        buf.clear();
    }

    Ok(out.trim().to_string())
}

pub async fn process_uploaded_file(
    bytes: Vec<u8>,
    raw_filename: &str,
    client: &Client,
    provider_cfg: &ProviderConfig,
    store: &LocalStore,
) -> Result<StoredDocument, AppError> {
    let filename = sanitize_filename(raw_filename);
    let size_bytes = bytes.len();

    if size_bytes == 0 {
        return Err(AppError::BadRequest("Uploaded file is empty.".to_string()));
    }
    if size_bytes > MAX_UPLOAD_BYTES {
        return Err(AppError::BadRequest(
            "File exceeds the 8 MB maximum upload limit.".to_string(),
        ));
    }

    let detected_mime = infer::get(&bytes)
        .map(|k| k.mime_type().to_string())
        .unwrap_or_else(|| "application/octet-stream".to_string());

    let lower_name = filename.to_lowercase();

    // 1. Explicitly block and log video / audio / unsupported media uploads
    if detected_mime.starts_with("video/")
        || detected_mime.starts_with("audio/")
        || lower_name.ends_with(".mp4")
        || lower_name.ends_with(".mov")
        || lower_name.ends_with(".avi")
        || lower_name.ends_with(".mkv")
        || lower_name.ends_with(".webm")
        || lower_name.ends_with(".mp3")
        || lower_name.ends_with(".wav")
    {
        let reason = format!(
            "Videos and audio files are not supported (detected: {detected_mime}). Please upload a PDF, DOCX, TXT/MD document, or PNG/JPG/WEBP image."
        );

        store
            .log_rejected_upload(RejectedUploadLog {
                timestamp: Utc::now().to_rfc3339(),
                filename,
                detected_mime,
                size_bytes,
                reason: reason.clone(),
            })
            .await?;

        return Err(AppError::UnsupportedMedia(reason));
    }

    // 2. Route supported documents and images
    let (detected_type, extracted_text) = if detected_mime == "application/pdf"
        || lower_name.ends_with(".pdf")
    {
        let pdf_bytes = bytes.clone();
        let text = tokio::task::spawn_blocking(move || {
            pdf_extract::extract_text_from_mem(&pdf_bytes)
        })
        .await
        .map_err(|e| AppError::Internal(format!("PDF worker panicked: {e}")))?
        .map_err(|_| {
            AppError::BadRequest(
                "Could not extract text from this PDF. If it is a scanned PDF, upload a screenshot/image instead."
                    .to_string(),
            )
        })?;

        ("pdf".to_string(), text)
    } else if lower_name.ends_with(".docx")
        && detected_mime == "application/vnd.openxmlformats-officedocument.wordprocessingml.document"
        || (lower_name.ends_with(".docx") && detected_mime == "application/zip")
    {
        let text = extract_docx_text(&bytes)?;
        ("docx".to_string(), text)
    } else if detected_mime == "image/png"
        || detected_mime == "image/jpeg"
        || detected_mime == "image/webp"
    {
        let text = transcribe_image_text(client, provider_cfg, &bytes, &detected_mime).await?;
        (detected_mime, text)
    } else if lower_name.ends_with(".txt") || lower_name.ends_with(".md") {
        let text = String::from_utf8(bytes).map_err(|_| {
            AppError::BadRequest("Text/Markdown file must be valid UTF-8.".to_string())
        })?;
        ("text".to_string(), text)
    } else {
        let reason = format!(
            "Unsupported file type ({detected_mime}). Only PDF, DOCX, TXT, MD, PNG, JPG, and WEBP files are accepted."
        );

        store
            .log_rejected_upload(RejectedUploadLog {
                timestamp: Utc::now().to_rfc3339(),
                filename,
                detected_mime,
                size_bytes,
                reason: reason.clone(),
            })
            .await?;

        return Err(AppError::UnsupportedMedia(reason));
    };

    let cleaned: String = extracted_text
        .chars()
        .filter(|&c| c == '\n' || c == '\r' || c == '\t' || !c.is_control())
        .collect::<String>()
        .trim()
        .to_string();

    if cleaned.is_empty() {
        return Err(AppError::BadRequest(
            "No readable text was found in the uploaded file.".to_string(),
        ));
    }

    let truncated: String = cleaned.chars().take(MAX_RESUME_CHARS).collect();

    let doc = StoredDocument {
        id: Uuid::new_v4().to_string(),
        filename,
        detected_type,
        extracted_text: truncated,
        created_at: Utc::now().to_rfc3339(),
    };

    store.save_document(doc).await
}