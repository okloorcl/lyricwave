use serde_json::json;
use thiserror::Error;

#[derive(Debug, Clone)]
pub struct OpenAiTextRequest {
    pub api_key: String,
    pub base_url: String,
    pub model: String,
    pub instructions: String,
    pub input: String,
    pub max_output_tokens: Option<u32>,
}

#[derive(Debug, Error)]
pub enum AiError {
    #[error("{0}")]
    Message(String),
}

pub fn openai_text(request: &OpenAiTextRequest) -> Result<String, AiError> {
    let client = reqwest::blocking::Client::new();
    let mut body = json!({
        "model": request.model,
        "instructions": request.instructions,
        "input": request.input,
    });
    if let Some(max_output_tokens) = request.max_output_tokens {
        body["max_output_tokens"] = json!(max_output_tokens);
    }

    let endpoint = format!("{}/v1/responses", request.base_url.trim_end_matches('/'));
    let response = client
        .post(endpoint)
        .bearer_auth(&request.api_key)
        .json(&body)
        .send()
        .map_err(|err| AiError::Message(format!("failed to call OpenAI Responses API: {err}")))?;
    let status = response.status();
    let value: serde_json::Value = response
        .json()
        .map_err(|err| AiError::Message(format!("failed to decode OpenAI response: {err}")))?;
    if !status.is_success() {
        return Err(AiError::Message(format_openai_error(status, &value)));
    }

    extract_output_text(&value)
        .ok_or_else(|| AiError::Message("OpenAI response did not include text output".to_string()))
}

fn format_openai_error(status: reqwest::StatusCode, value: &serde_json::Value) -> String {
    let message = value
        .get("error")
        .and_then(|error| error.get("message"))
        .and_then(|message| message.as_str())
        .unwrap_or("unknown OpenAI API error");
    format!("OpenAI API error {status}: {message}")
}

fn extract_output_text(value: &serde_json::Value) -> Option<String> {
    if let Some(text) = value.get("output_text").and_then(|text| text.as_str()) {
        if !text.trim().is_empty() {
            return Some(text.to_string());
        }
    }

    let mut parts = Vec::new();
    for item in value.get("output")?.as_array()? {
        let Some(content) = item.get("content").and_then(|content| content.as_array()) else {
            continue;
        };
        for part in content {
            if let Some(text) = part.get("text").and_then(|text| text.as_str()) {
                if !text.trim().is_empty() {
                    parts.push(text.to_string());
                }
            }
        }
    }

    (!parts.is_empty()).then(|| parts.join("\n"))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn extracts_output_text_shortcut() {
        let value = json!({ "output_text": "hello" });
        assert_eq!(extract_output_text(&value), Some("hello".to_string()));
    }

    #[test]
    fn extracts_text_from_output_items() {
        let value = json!({
            "output": [{
                "content": [
                    { "type": "output_text", "text": "hello" },
                    { "type": "output_text", "text": "world" }
                ]
            }]
        });
        assert_eq!(
            extract_output_text(&value),
            Some("hello\nworld".to_string())
        );
    }
}
