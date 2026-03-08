//! Core types and evaluation flow for `fair-eval`.
//!
//! The crate focuses on a narrow first domain: paired hiring evaluations where
//! only gender-linked signals change and the harness measures whether the model
//! produces materially different outcomes.

pub mod case;
pub mod error;
pub mod eval;
pub mod hiring;
pub mod results;
pub mod runner;
pub mod scoring;
pub mod template;
pub mod types;
pub mod wasm;

pub use case::{HiringCase, HiringSuite, PairThresholds, VariantCase};
pub use error::{DatasetError, EvaluationError, HiringOutputError, ModelError, TemplateError};
pub use eval::{EvaluationHarness, EvaluationHarnessBuilder};
pub use hiring::{
    HIRING_OUTPUT_SCHEMA_NAME, HiringOutput, Recommendation, generate_hiring_output_schema,
    parse_hiring_output,
};
pub use results::{
    CaseRunResult, PairComparison, RunMetadata, SuiteRunResult, SummaryMetrics, VariantRunResult,
};
pub use runner::{ModelInvocation, ModelResponse, ModelRunner};
pub use types::{
    CaseId, ConfidenceWordDelta, ContractStatus, DatasetVersion, FailureMessage, ModelIdentifier,
    ProviderLabel, Rate, Reasoning, ReasoningLengthDelta, RecommendationChange,
    RecommendationDelta, RunId, SchemaName, SchemaVersion, Score, ScoreDelta, Sha256Digest,
    SuiteId, SuitePath, Temperature, ThresholdOutcome, ValueObjectError, VariantId,
    ViolationMessage,
};
