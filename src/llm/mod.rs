//! OpenAI LLM client with retry logic.

use async_openai::{
    config::OpenAIConfig,
    types::{
        ChatCompletionRequestMessage, ChatCompletionRequestSystemMessage,
        ChatCompletionRequestUserMessage, CreateChatCompletionRequestArgs,
    },
    Client,
};
use std::sync::OnceLock;

static CLIENT: OnceLock<Client<OpenAIConfig>> = OnceLock::new();

/// Get or create the OpenAI client singleton.
fn get_client(api_key: &str) -> &'static Client<OpenAIConfig> {
    CLIENT.get_or_init(|| {
        let config = OpenAIConfig::new().with_api_key(api_key);
        Client::with_config(config)
    })
}

/// Send a chat completion request with retry on rate limits.
///
/// Returns the assistant message content.
pub async fn chat(
    api_key: &str,
    model: &str,
    system: &str,
    user: &str,
    temperature: f32,
    max_tokens: u32,
    json_mode: bool,
) -> anyhow::Result<String> {
    let client = get_client(api_key);

    let messages = vec![
        ChatCompletionRequestMessage::System(
            ChatCompletionRequestSystemMessage::from(system),
        ),
        ChatCompletionRequestMessage::User(
            ChatCompletionRequestUserMessage::from(user),
        ),
    ];

    let mut request_builder = CreateChatCompletionRequestArgs::default();
    request_builder
        .model(model)
        .messages(messages)
        .temperature(temperature)
        .max_tokens(max_tokens);

    // json_mode: we rely on the system prompt to request JSON output,
    // as the response_format API varies across async-openai versions.
    let _ = json_mode;

    let request = request_builder.build()?;

    // Retry with exponential backoff on rate limit errors
    let max_retries = 5u32;
    let base_delay_secs = 10u64;

    for attempt in 0..max_retries {
        match client.chat().create(request.clone()).await {
            Ok(response) => {
                let content = response
                    .choices
                    .first()
                    .and_then(|c| c.message.content.clone())
                    .unwrap_or_default();
                return Ok(content);
            }
            Err(e) => {
                let err_str = e.to_string();
                if err_str.contains("429") || err_str.to_lowercase().contains("rate") {
                    let delay = base_delay_secs * 2u64.pow(attempt);
                    tracing::warn!(
                        attempt = attempt + 1,
                        max_retries,
                        delay_secs = delay,
                        "Rate limited, retrying: {}",
                        err_str
                    );
                    if attempt == max_retries - 1 {
                        return Err(anyhow::anyhow!("Rate limit exceeded after {} retries: {}", max_retries, e));
                    }
                    tokio::time::sleep(std::time::Duration::from_secs(delay)).await;
                } else {
                    return Err(anyhow::anyhow!("OpenAI API error: {}", e));
                }
            }
        }
    }

    Err(anyhow::anyhow!("Exhausted all retries"))
}

/// Convenience: chat that expects JSON output.
pub async fn chat_json(
    api_key: &str,
    model: &str,
    system: &str,
    user: &str,
) -> anyhow::Result<serde_json::Value> {
    let raw = chat(api_key, model, system, user, 0.3, 4096, true).await?;
    let parsed: serde_json::Value = serde_json::from_str(&raw)
        .map_err(|e| anyhow::anyhow!("Failed to parse LLM JSON response: {} — raw: {}", e, &raw[..raw.len().min(500)]))?;
    Ok(parsed)
}
