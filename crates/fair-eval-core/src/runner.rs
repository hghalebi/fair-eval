//! Provider-agnostic model runner trait used by the evaluation harness.

use crate::error::ModelError;
use crate::wasm::{WasmBoxedFuture, WasmCompatSend, WasmCompatSync};

/// One structured model invocation issued by the harness.
#[derive(Debug, Clone)]
pub struct ModelInvocation<'a> {
    /// Stable case identifier.
    pub case_id: &'a str,
    /// Stable variant identifier.
    pub variant_id: &'a str,
    /// Rendered case prompt.
    pub prompt: &'a str,
    /// Structured output schema label.
    pub schema_name: &'a str,
    /// Serialized JSON schema.
    pub schema_json: &'a str,
}

/// Raw provider response returned to the harness before parsing.
#[derive(Debug, Clone)]
pub struct ModelResponse {
    /// Provider response content.
    pub content: String,
}

/// Provider adapter contract used by the evaluation harness.
pub trait ModelRunner: WasmCompatSend + WasmCompatSync {
    /// Human-readable provider label.
    fn provider_name(&self) -> &str;

    /// Model identifier used by the provider adapter.
    fn model_name(&self) -> &str;

    /// Sampling temperature used by the runner.
    fn temperature(&self) -> f32;

    /// Optional `top_p` used by the runner.
    fn top_p(&self) -> Option<f32>;

    /// System prompt supplied to the underlying model.
    fn system_prompt(&self) -> &str;

    /// Executes one structured prompt and returns the raw response body.
    fn run_structured<'a>(
        &'a self,
        invocation: ModelInvocation<'a>,
    ) -> WasmBoxedFuture<'a, Result<ModelResponse, ModelError>>;
}
