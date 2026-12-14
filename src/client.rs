use futures_util::StreamExt;
use serde::{Deserialize, Serialize};
use std::error::Error;

const DEFAULT_BASE_URL: &str = "https://openrouter.ai/api/v1";

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct Message {
    pub role: String,
    pub content: String,
}

impl Message {
    pub fn system(content: impl Into<String>) -> Self {
        Self {
            role: "system".to_string(),
            content: content.into(),
        }
    }

    pub fn user(content: impl Into<String>) -> Self {
        Self {
            role: "user".to_string(),
            content: content.into(),
        }
    }

    pub fn assistant(content: impl Into<String>) -> Self {
        Self {
            role: "assistant".to_string(),
            content: content.into(),
        }
    }
}

#[derive(Serialize)]
struct ChatRequest<'a> {
    model: &'a str,
    messages: &'a [Message],
    stream: bool,
}

#[derive(Deserialize)]
struct StreamChunk {
    choices: Vec<StreamChoice>,
}

#[derive(Deserialize)]
struct StreamChoice {
    delta: StreamDelta,
}

#[derive(Deserialize)]
struct StreamDelta {
    content: Option<String>,
}

pub enum SseEvent {
    Content(String),
    Done,
    Ignore,
}

/// Parses a single SSE line from OpenRouter's streaming response.
pub fn parse_sse_line(line: &str) -> Result<SseEvent, serde_json::Error> {
    let trimmed = line.trim();
    if trimmed.is_empty() || trimmed.starts_with(':') {
        return Ok(SseEvent::Ignore);
    }

    let Some(data) = trimmed.strip_prefix("data:") else {
        return Ok(SseEvent::Ignore);
    };
    let data = data.trim();

    if data == "[DONE]" {
        return Ok(SseEvent::Done);
    }

    let chunk: StreamChunk = serde_json::from_str(data)?;
    if let Some(content) = chunk
        .choices
        .into_iter()
        .next()
        .and_then(|choice| choice.delta.content)
        && !content.is_empty()
    {
        return Ok(SseEvent::Content(content));
    }

    Ok(SseEvent::Ignore)
}

pub struct OpenRouterClient {
    api_key: String,
    http: reqwest::Client,
    base_url: String,
}

impl OpenRouterClient {
    pub fn new(api_key: impl Into<String>) -> Self {
        Self {
            api_key: api_key.into(),
            http: reqwest::Client::new(),
            base_url: DEFAULT_BASE_URL.to_string(),
        }
    }

    pub async fn stream_chat<F>(
        &self,
        model: &str,
        messages: &[Message],
        mut on_chunk: F,
    ) -> Result<String, Box<dyn Error>>
    where
        F: FnMut(&str),
    {
        let url = format!("{}/chat/completions", self.base_url);
        let body = ChatRequest {
            model,
            messages,
            stream: true,
        };

        let response = self
            .http
            .post(&url)
            .bearer_auth(&self.api_key)
            .header("HTTP-Referer", "https://localhost/openrouter-chat")
            .header("X-Title", "openrouter-chat")
            .json(&body)
            .send()
            .await?;

        let status = response.status();
        if !status.is_success() {
            let err_body = response.text().await.unwrap_or_default();
            return Err(format!("API error ({status}): {err_body}").into());
        }

        let mut stream = response.bytes_stream();
        let mut buffer = Vec::<u8>::new();
        let mut full_content = String::new();

        while let Some(chunk_res) = stream.next().await {
            let chunk = chunk_res?;
            buffer.extend_from_slice(&chunk);

            while let Some(newline_pos) = buffer.iter().position(|&b| b == b'\n') {
                let line_bytes: Vec<u8> = buffer.drain(..=newline_pos).collect();
                let line = String::from_utf8_lossy(&line_bytes);

                match parse_sse_line(&line) {
                    Ok(SseEvent::Content(text)) => {
                        on_chunk(&text);
                        full_content.push_str(&text);
                    }
                    Ok(SseEvent::Done) => return Ok(full_content),
                    Ok(SseEvent::Ignore) => {}
                    Err(_) => {}
                }
            }
        }

        if !buffer.is_empty() {
            let line = String::from_utf8_lossy(&buffer);
            if let Ok(SseEvent::Content(text)) = parse_sse_line(&line) {
                on_chunk(&text);
                full_content.push_str(&text);
            }
        }

        Ok(full_content)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_content_chunk() {
        let line = r#"data: {"choices":[{"delta":{"content":"こんにちは"}}]}"#;
        match parse_sse_line(line).unwrap() {
            SseEvent::Content(text) => assert_eq!(text, "こんにちは"),
            _ => panic!("expected content event"),
        }
    }

    #[test]
    fn parses_done_marker() {
        assert!(matches!(parse_sse_line("data: [DONE]").unwrap(), SseEvent::Done));
    }

    #[test]
    fn ignores_comments_and_empty_lines() {
        assert!(matches!(parse_sse_line("").unwrap(), SseEvent::Ignore));
        assert!(matches!(
            parse_sse_line(": OPENROUTER PROCESSING").unwrap(),
            SseEvent::Ignore
        ));
    }
}
