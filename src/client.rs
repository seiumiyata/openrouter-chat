use pulldown_cmark::{Event, Options, Parser, html};
use serde::{Deserialize, Serialize};

pub const MUSE_SPARK_CONTRIBUTOR_ID: &str = "meta/muse-spark-1.3";
pub const FREE_ROUTER_ID: &str = "openrouter/free";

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

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct ModelPricing {
    pub prompt: Option<String>,
    pub completion: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct ModelInfo {
    pub id: String,
    pub name: Option<String>,
    pub pricing: Option<ModelPricing>,
}

impl ModelInfo {
    pub fn display_name(&self) -> &str {
        self.name.as_deref().unwrap_or(&self.id)
    }

    pub fn is_free(&self) -> bool {
        if self.id == FREE_ROUTER_ID || self.id.ends_with(":free") {
            return true;
        }
        if let Some(pricing) = &self.pricing {
            let p_zero = pricing.prompt.as_deref() == Some("0");
            let c_zero = pricing.completion.as_deref() == Some("0");
            return p_zero && c_zero;
        }
        false
    }

    pub fn is_muse_spark_contributor_1_3(&self) -> bool {
        self.id == MUSE_SPARK_CONTRIBUTOR_ID
            || self.id == "meta/muse-spark-1.3-contributor"
            || self.id.starts_with("meta/muse-spark")
    }

    pub fn is_deepseek(&self) -> bool {
        self.id.to_lowercase().contains("deepseek")
    }
}

#[derive(Debug, Deserialize)]
pub struct ModelsResponse {
    pub data: Vec<ModelInfo>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ModelFilter {
    Recommended,
    FreeOnly,
    All,
}

pub fn filter_models(models: &[ModelInfo], filter: ModelFilter, query: &str) -> Vec<ModelInfo> {
    let q = query.trim().to_lowercase();
    let mut filtered: Vec<ModelInfo> = models
        .iter()
        .filter(|m| match filter {
            ModelFilter::Recommended => {
                m.is_free() || m.is_muse_spark_contributor_1_3() || m.is_deepseek()
            }
            ModelFilter::FreeOnly => m.is_free(),
            ModelFilter::All => true,
        })
        .filter(|m| {
            if q.is_empty() {
                return true;
            }
            m.id.to_lowercase().contains(&q)
                || m.display_name().to_lowercase().contains(&q)
        })
        .cloned()
        .collect();

    filtered.sort_by(|a, b| {
        let rank = |m: &ModelInfo| -> u8 {
            if m.id == MUSE_SPARK_CONTRIBUTOR_ID {
                0
            } else if m.id == FREE_ROUTER_ID {
                1
            } else if m.is_muse_spark_contributor_1_3() {
                2
            } else if m.is_free() {
                3
            } else if m.is_deepseek() {
                4
            } else {
                5
            }
        };
        rank(a).cmp(&rank(b)).then_with(|| a.id.cmp(&b.id))
    });

    filtered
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

/// Converts Markdown to HTML while escaping any raw HTML tags to prevent XSS.
pub fn render_markdown_safe(markdown: &str) -> String {
    let mut options = Options::empty();
    options.insert(Options::ENABLE_TABLES);
    options.insert(Options::ENABLE_STRIKETHROUGH);
    options.insert(Options::ENABLE_TASKLISTS);

    let parser = Parser::new_ext(markdown, options).map(|event| match event {
        Event::Html(raw) | Event::InlineHtml(raw) => Event::Text(raw),
        other => other,
    });

    let mut html_output = String::new();
    html::push_html(&mut html_output, parser);
    html_output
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

    #[test]
    fn filters_recommended_models_free_and_muse_spark() {
        let models = vec![
            ModelInfo {
                id: "openai/gpt-4o".to_string(),
                name: Some("GPT-4o".to_string()),
                pricing: Some(ModelPricing {
                    prompt: Some("0.0000025".to_string()),
                    completion: Some("0.00001".to_string()),
                }),
            },
            ModelInfo {
                id: "google/gemma-4-31b-it:free".to_string(),
                name: Some("Gemma 4 31B (free)".to_string()),
                pricing: None,
            },
            ModelInfo {
                id: MUSE_SPARK_CONTRIBUTOR_ID.to_string(),
                name: Some("Meta: Muse Spark 1.3 Contributor".to_string()),
                pricing: Some(ModelPricing {
                    prompt: Some("0.000001".to_string()),
                    completion: Some("0.000002".to_string()),
                }),
            },
        ];

        let rec = filter_models(&models, ModelFilter::Recommended, "");
        assert_eq!(rec.len(), 2);
        assert_eq!(rec[0].id, MUSE_SPARK_CONTRIBUTOR_ID);
        assert_eq!(rec[1].id, "google/gemma-4-31b-it:free");

        let free = filter_models(&models, ModelFilter::FreeOnly, "");
        assert_eq!(free.len(), 1);
        assert_eq!(free[0].id, "google/gemma-4-31b-it:free");
    }

    #[test]
    fn renders_markdown_and_escapes_raw_html() {
        let md = "# 見出し\n\n**太字** と `code`\n\n<script>alert(1)</script>";
        let out = render_markdown_safe(md);
        assert!(out.contains("<h1>見出し</h1>"));
        assert!(out.contains("<strong>太字</strong>"));
        assert!(out.contains("<code>code</code>"));
        assert!(!out.contains("<script>"));
        assert!(out.contains("&lt;script&gt;"));
    }
}
