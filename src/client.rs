use serde::{Deserialize, Serialize};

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
pub struct ChatRequest<'a> {
    pub model: &'a str,
    pub messages: &'a [Message],
    pub stream: bool,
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
