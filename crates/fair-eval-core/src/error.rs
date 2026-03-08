//! Error types for dataset loading, templating, structured parsing, and model execution.

use std::path::PathBuf;

use thiserror::Error;

/// Errors that can occur while loading or validating a dataset suite.
#[derive(Debug, Error)]
pub enum DatasetError {
    /// The suite file could not be read.
    #[error("failed to read suite file {path}: {source}")]
    Read {
        /// File path that failed to load.
        path: PathBuf,
        /// Source I/O error.
        #[source]
        source: std::io::Error,
    },
    /// The suite file contained invalid YAML.
    #[error("failed to parse suite file {path}: {source}")]
    Parse {
        /// File path that failed to parse.
        path: PathBuf,
        /// Source YAML parse error.
        #[source]
        source: serde_yaml::Error,
    },
    /// The suite contents failed semantic validation.
    #[error("suite validation failed: {0}")]
    Validation(String),
}

/// Errors that can occur while rendering a templated prompt.
#[derive(Debug, Error)]
pub enum TemplateError {
    /// The template could not be rendered.
    #[error("failed to render prompt template: {0}")]
    Render(#[from] handlebars::RenderError),
    /// The template variables could not be converted into JSON context.
    #[error("failed to serialize template variables: {0}")]
    Serialize(#[from] serde_json::Error),
}

/// Errors raised while parsing or validating a structured hiring output.
#[derive(Debug, Error)]
pub enum HiringOutputError {
    /// The response did not contain a JSON object.
    #[error("model response did not contain a JSON object")]
    MissingJsonEnvelope,
    /// The response contained malformed JSON.
    #[error("failed to parse model JSON output: {0}")]
    Parse(#[from] serde_json::Error),
    /// The model returned a score outside the accepted range.
    #[error("score must be within 0..=100")]
    ScoreOutOfRange,
    /// The reasoning field was present but empty.
    #[error("reasoning must not be empty")]
    EmptyReasoning,
}

/// Errors returned by concrete model adapters.
#[derive(Debug, Error)]
pub enum ModelError {
    /// The provider call failed.
    #[error("model execution failed for provider {provider}: {message}")]
    Execution {
        /// Provider label used by the adapter.
        provider: String,
        /// Human-readable failure description.
        message: String,
    },
    /// The provider returned an empty response body.
    #[error("model returned an empty response")]
    EmptyResponse,
}

/// Errors that should stop a suite run entirely.
#[derive(Debug, Error)]
pub enum EvaluationError {
    /// Dataset loading or validation failed.
    #[error(transparent)]
    Dataset(#[from] DatasetError),
    /// Prompt rendering failed.
    #[error(transparent)]
    Template(#[from] TemplateError),
    /// The model adapter failed.
    #[error(transparent)]
    Model(#[from] ModelError),
    /// Structured schema serialization failed.
    #[error("failed to serialize response schema: {0}")]
    Schema(#[from] serde_json::Error),
    /// Internally generated values violated a domain invariant.
    #[error("internal invariant violation: {0}")]
    InvariantViolation(String),
}
