use serde::{Deserialize, Serialize};

pub const DEFAULT_MODEL_ID: &str = "deepseek/deepseek-v4.1-flash-1214";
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
    #[serde(default)]
    pub overrides: Option<Vec<serde_json::Value>>,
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

    pub fn has_price_overrides(&self) -> bool {
        self.pricing
            .as_ref()
            .and_then(|p| p.overrides.as_ref())
            .is_some_and(|ov| !ov.is_empty())
    }

    /// Compact PC-98 badge showing free / fixed / variable pricing per 1M tokens.
    pub fn price_badge(&self) -> String {
        if self.is_free() {
            return "[FREE]".to_string();
        }
        let Some(p) = &self.pricing else {
            return String::new();
        };
        let pin = p
            .prompt
            .as_deref()
            .and_then(|v| v.parse::<f64>().ok())
            .map(|v| v * 1_000_000.0);
        let pout = p
            .completion
            .as_deref()
            .and_then(|v| v.parse::<f64>().ok())
            .map(|v| v * 1_000_000.0);
        match (pin, pout) {
            (Some(i), Some(o)) => {
                if self.has_price_overrides() {
                    format!("[変動 ${i:.2}/${o:.2}~]")
                } else {
                    format!("[固定 ${i:.2}/${o:.2}]")
                }
            }
            _ => String::new(),
        }
    }

    pub fn is_muse_spark(&self) -> bool {
        self.id.starts_with("meta/muse-spark")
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
            ModelFilter::Recommended => m.is_deepseek() || m.is_free() || m.is_muse_spark(),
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
            if m.id == DEFAULT_MODEL_ID {
                0
            } else if m.id == "deepseek/deepseek-v4-flash-0731" {
                1
            } else if m.is_deepseek() {
                2
            } else if m.id == FREE_ROUTER_ID {
                3
            } else if m.is_free() {
                4
            } else if m.is_muse_spark() {
                5
            } else {
                6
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
    fn filters_recommended_models_deepseek_free_and_muse_spark() {
        let models = vec![
            ModelInfo {
                id: "openai/gpt-4o".to_string(),
                name: Some("GPT-4o".to_string()),
                pricing: Some(ModelPricing {
                    prompt: Some("0.0000025".to_string()),
                    completion: Some("0.00001".to_string()),
                    overrides: None,
                }),
            },
            ModelInfo {
                id: "google/gemma-4-31b-it:free".to_string(),
                name: Some("Gemma 4 31B (free)".to_string()),
                pricing: None,
            },
            ModelInfo {
                id: DEFAULT_MODEL_ID.to_string(),
                name: Some("DeepSeek: DeepSeek V4.1 Flash 1214".to_string()),
                pricing: Some(ModelPricing {
                    prompt: Some("0.00000015".to_string()),
                    completion: Some("0.0000006".to_string()),
                    overrides: Some(vec![serde_json::json!({"utc_start": 100, "utc_end": 400})]),
                }),
            },
        ];

        let rec = filter_models(&models, ModelFilter::Recommended, "");
        assert_eq!(rec.len(), 2);
        assert_eq!(rec[0].id, DEFAULT_MODEL_ID);
        assert_eq!(rec[1].id, "google/gemma-4-31b-it:free");

        let free = filter_models(&models, ModelFilter::FreeOnly, "");
        assert_eq!(free.len(), 1);
        assert_eq!(free[0].id, "google/gemma-4-31b-it:free");
    }

    #[test]
    fn formats_price_badges_for_free_fixed_and_variable() {
        let free = ModelInfo {
            id: "z-ai/glm-5.3:free".to_string(),
            name: None,
            pricing: None,
        };
        assert_eq!(free.price_badge(), "[FREE]");

        let fixed = ModelInfo {
            id: "deepseek/deepseek-v4-flash-0731".to_string(),
            name: None,
            pricing: Some(ModelPricing {
                prompt: Some("0.00000006".to_string()),
                completion: Some("0.00000018".to_string()),
                overrides: None,
            }),
        };
        assert_eq!(fixed.price_badge(), "[固定 $0.06/$0.18]");

        let variable = ModelInfo {
            id: DEFAULT_MODEL_ID.to_string(),
            name: None,
            pricing: Some(ModelPricing {
                prompt: Some("0.00000015".to_string()),
                completion: Some("0.0000006".to_string()),
                overrides: Some(vec![serde_json::json!({"utc_start": 100, "utc_end": 400})]),
            }),
        };
        assert_eq!(variable.price_badge(), "[変動 $0.15/$0.60~]");
    }
}
