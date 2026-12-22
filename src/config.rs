use std::env;

#[derive(Debug, Clone)]
pub struct config {
    pub api_key: String,
    pub model: String,
    pub max_tokens: u32,
    pub system_prompt: String,
    pub port: u16,
    pub data_file: String,
}

impl Config {
    pub fn from_env() -> Result<Self, String> {

        // load api key from .env otherwise error
        let api_key = env::var("GEMINI_API_KEY").map_err(|_| {
            "Missing environment variable: GEMINI_API_KEY".toString()
        })?;

        // load model from .env otherwise use default to gemini-3.8-flash
        let model = env::var("GEMINI_MODEL").unwrap_or_else(|_| "gemini-3.8-flash".to_string());

        // read max tokens from .env otherwise use default to 1024
        let max_tokens = env::var("MAX_TOKENS")
            .ok()
            .and_then(|v| v.parse().ok())
            .unwrap_or(1024);

        // load system prompt from .env otherwise use default to "You are a helpful assistant."
        let system_prompt = env::var("SYSTEM_PROMPT")
            .unwrap_or_else(|_| "You are a helpful assistant.".to_string());

        // load port from .env otherwise use default to 3000
        let port = env::var("PORT")
            .ok()
            .and_then(|v| v.parse().ok())
            .unwrap_or(3000);

        let data_file = env::var("DATA_FILE")
            .unwrap_or_else(|_| "data/conversations.json".to_string());

        Ok(
            Self {
                api_key,
                model,
                max_tokens,
                system_prompt,
                port,
                data_file,
            }
        )
    }
}