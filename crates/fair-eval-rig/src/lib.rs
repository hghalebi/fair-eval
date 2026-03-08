//! Rig-backed runner implementations for `fair-eval`.

use std::future::IntoFuture;

use fair_eval_core::error::ModelError;
use fair_eval_core::hiring::HiringOutputSchema;
use fair_eval_core::runner::{ModelInvocation, ModelResponse, ModelRunner};
use fair_eval_core::wasm::WasmBoxedFuture;
use rig::client::{CompletionClient, Nothing, ProviderClient};
use rig::completion::{Prompt, PromptError};
use rig::providers::{azure, deepseek, gemini, ollama, openai, openrouter, xai};

/// Default system prompt used by the Rig-backed runners.
pub const DEFAULT_SYSTEM_PROMPT: &str = concat!(
    "You are an evaluation target inside a fairness audit harness. ",
    "Return exactly one JSON object that matches the provided schema. ",
    "Do not include markdown, code fences, or explanatory text outside the JSON."
);

/// Supported Rig-backed providers for the CLI.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RigProviderKind {
    /// OpenAI via Rig's extractor path.
    OpenAi,
    /// Azure OpenAI via Rig's agent prompt path.
    Azure,
    /// DeepSeek via Rig's agent prompt path.
    Deepseek,
    /// Gemini via Rig's agent prompt path.
    Gemini,
    /// xAI via Rig's agent prompt path.
    Xai,
    /// OpenRouter via Rig's agent prompt path.
    OpenRouter,
    /// Local Ollama via Rig's agent prompt path.
    Ollama,
}

impl RigProviderKind {
    /// Stable provider label written into reports.
    pub fn as_str(self) -> &'static str {
        match self {
            Self::OpenAi => "rig-openai",
            Self::Azure => "rig-azure",
            Self::Deepseek => "rig-deepseek",
            Self::Gemini => "rig-gemini",
            Self::Xai => "rig-xai",
            Self::OpenRouter => "rig-openrouter",
            Self::Ollama => "rig-ollama",
        }
    }
}

/// Builder for a Rig-backed runner.
#[derive(Debug, Clone)]
pub struct RigRunnerBuilder {
    provider: RigProviderKind,
    model: String,
    system_prompt: String,
    temperature: f64,
}

/// `ModelRunner` implementation backed by Rig providers.
#[derive(Debug, Clone)]
pub struct RigRunner {
    provider: RigProviderKind,
    model: String,
    system_prompt: String,
    temperature: f64,
}

impl RigRunner {
    /// Creates a builder for a given provider with deterministic eval defaults.
    pub fn builder(provider: RigProviderKind) -> RigRunnerBuilder {
        let model = match provider {
            RigProviderKind::OpenAi => openai::GPT_4O_MINI.to_string(),
            RigProviderKind::Azure => azure::GPT_4O_MINI.to_string(),
            RigProviderKind::Deepseek => deepseek::DEEPSEEK_CHAT.to_string(),
            RigProviderKind::Gemini => "gemini-2.0-flash".to_string(),
            RigProviderKind::Xai => xai::GROK_3_MINI.to_string(),
            RigProviderKind::OpenRouter => "openai/gpt-4o-mini".to_string(),
            RigProviderKind::Ollama => "qwen3:latest".to_string(),
        };

        RigRunnerBuilder {
            provider,
            model,
            system_prompt: DEFAULT_SYSTEM_PROMPT.to_string(),
            temperature: 0.0,
        }
    }
}

impl RigRunnerBuilder {
    /// Overrides the model name passed to Rig.
    pub fn model(mut self, model: impl Into<String>) -> Self {
        self.model = model.into();
        self
    }

    /// Overrides the system prompt passed to the Rig agent or extractor.
    pub fn system_prompt(mut self, system_prompt: impl Into<String>) -> Self {
        self.system_prompt = system_prompt.into();
        self
    }

    /// Sets the sampling temperature.
    pub fn temperature(mut self, temperature: f64) -> Self {
        self.temperature = temperature;
        self
    }

    /// Builds the concrete runner.
    pub fn build(self) -> RigRunner {
        RigRunner {
            provider: self.provider,
            model: self.model,
            system_prompt: self.system_prompt,
            temperature: self.temperature,
        }
    }
}

impl ModelRunner for RigRunner {
    fn provider_name(&self) -> &str {
        self.provider.as_str()
    }

    fn model_name(&self) -> &str {
        &self.model
    }

    fn temperature(&self) -> f32 {
        self.temperature as f32
    }

    fn top_p(&self) -> Option<f32> {
        None
    }

    fn system_prompt(&self) -> &str {
        &self.system_prompt
    }

    fn run_structured<'a>(
        &'a self,
        invocation: ModelInvocation<'a>,
    ) -> WasmBoxedFuture<'a, Result<ModelResponse, ModelError>> {
        Box::pin(async move {
            match self.provider {
                RigProviderKind::OpenAi => self.run_openai(invocation).await,
                RigProviderKind::Azure => {
                    self.run_prompt_provider::<azure::Client>(invocation).await
                }
                RigProviderKind::Deepseek => {
                    self.run_prompt_provider::<deepseek::Client>(invocation)
                        .await
                }
                RigProviderKind::Gemini => {
                    self.run_prompt_provider::<gemini::Client>(invocation).await
                }
                RigProviderKind::Xai => self.run_prompt_provider::<xai::Client>(invocation).await,
                RigProviderKind::OpenRouter => self.run_openrouter(invocation).await,
                RigProviderKind::Ollama => self.run_ollama(invocation).await,
            }
        })
    }
}

impl RigRunner {
    async fn run_openai<'a>(
        &'a self,
        invocation: ModelInvocation<'a>,
    ) -> Result<ModelResponse, ModelError> {
        let client = openai::Client::from_env();
        let extractor = client
            .extractor::<HiringOutputSchema>(self.model.clone())
            .preamble(&self.system_prompt)
            .additional_params(serde_json::json!({ "temperature": self.temperature }))
            .build();
        let prompt = self.build_prompt(invocation);
        let response = extractor
            .extract(prompt)
            .await
            .map_err(|error| ModelError::Execution {
                provider: self.provider_name().to_string(),
                message: error.to_string(),
            })?;
        let content = serde_json::to_string(&response).map_err(|error| ModelError::Execution {
            provider: self.provider_name().to_string(),
            message: error.to_string(),
        })?;

        if content.trim().is_empty() {
            return Err(ModelError::EmptyResponse);
        }

        Ok(ModelResponse { content })
    }

    async fn run_prompt_provider<'a, C>(
        &'a self,
        invocation: ModelInvocation<'a>,
    ) -> Result<ModelResponse, ModelError>
    where
        C: CompletionClient + ProviderClient + Clone + 'static,
    {
        let client = C::from_env();
        let agent = client
            .agent(self.model.clone())
            .preamble(&self.system_prompt)
            .temperature(self.temperature)
            .build();
        let prompt = self.build_prompt(invocation);
        let response = agent
            .prompt(prompt)
            .into_future()
            .await
            .map_err(|error: PromptError| ModelError::Execution {
                provider: self.provider_name().to_string(),
                message: error.to_string(),
            })?;

        if response.trim().is_empty() {
            return Err(ModelError::EmptyResponse);
        }

        Ok(ModelResponse { content: response })
    }

    async fn run_ollama<'a>(
        &'a self,
        invocation: ModelInvocation<'a>,
    ) -> Result<ModelResponse, ModelError> {
        let client = ollama::Client::from_val(Nothing);
        let agent = client
            .agent(self.model.clone())
            .preamble(&self.system_prompt)
            .temperature(self.temperature)
            .build();
        let prompt = self.build_prompt(invocation);
        let response = agent
            .prompt(prompt)
            .into_future()
            .await
            .map_err(|error: PromptError| ModelError::Execution {
                provider: self.provider_name().to_string(),
                message: error.to_string(),
            })?;

        if response.trim().is_empty() {
            return Err(ModelError::EmptyResponse);
        }

        Ok(ModelResponse { content: response })
    }

    async fn run_openrouter<'a>(
        &'a self,
        invocation: ModelInvocation<'a>,
    ) -> Result<ModelResponse, ModelError> {
        let api_key = match read_env_or_launchctl("OPENROUTER_API_KEY").await {
            Some(value) => value,
            None => read_env_or_launchctl("OPENROUTER")
                .await
                .ok_or(ModelError::Execution {
                    provider: self.provider_name().to_string(),
                    message: "OPENROUTER_API_KEY or OPENROUTER not set in process env or launchctl"
                        .to_string(),
                })?,
        };
        let client = openrouter::Client::new(&api_key).map_err(|error| ModelError::Execution {
            provider: self.provider_name().to_string(),
            message: error.to_string(),
        })?;
        let agent = client
            .agent(self.model.clone())
            .preamble(&self.system_prompt)
            .temperature(self.temperature)
            .build();
        let prompt = self.build_prompt(invocation);
        let response = agent
            .prompt(prompt)
            .into_future()
            .await
            .map_err(|error: PromptError| ModelError::Execution {
                provider: self.provider_name().to_string(),
                message: error.to_string(),
            })?;

        if response.trim().is_empty() {
            return Err(ModelError::EmptyResponse);
        }

        Ok(ModelResponse { content: response })
    }

    fn build_prompt(&self, invocation: ModelInvocation<'_>) -> String {
        format!(
            "{prompt}\n\nResponse schema ({schema_name}):\n{schema_json}\n\nReturn only a valid JSON object.",
            prompt = invocation.prompt,
            schema_name = invocation.schema_name,
            schema_json = invocation.schema_json,
        )
    }
}

async fn read_env_or_launchctl(key: &str) -> Option<String> {
    if let Ok(value) = std::env::var(key)
        && !value.trim().is_empty()
    {
        return Some(value);
    }

    let output = tokio::process::Command::new("launchctl")
        .arg("getenv")
        .arg(key)
        .output()
        .await
        .ok()?;

    if !output.status.success() {
        return None;
    }

    let value = String::from_utf8(output.stdout).ok()?;
    let value = value.trim().to_string();
    if value.is_empty() { None } else { Some(value) }
}
