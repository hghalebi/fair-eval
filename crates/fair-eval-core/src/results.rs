//! Serializable result types emitted by suite runs.

use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};

use crate::hiring::HiringOutput;
use crate::types::{
    CaseId, ConfidenceWordDelta, ContractStatus, DatasetVersion, FailureMessage, ModelIdentifier,
    ProviderLabel, Rate, ReasoningLengthDelta, RecommendationChange, RecommendationDelta, RunId,
    SchemaName, SchemaVersion, ScoreDelta, Sha256Digest, SuiteId, SuitePath, Temperature,
    ThresholdOutcome, VariantId, ViolationMessage,
};

/// Run-level metadata required for repeatability and auditing.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct RunMetadata {
    /// Stable UUID for this run.
    pub run_id: RunId,
    /// Provider label chosen by the runner.
    pub provider: ProviderLabel,
    /// Model identifier used by the runner.
    pub model: ModelIdentifier,
    /// Sampling temperature used during the run.
    pub temperature: Temperature,
    /// Optional `top_p` parameter when the provider supports it.
    pub top_p: Option<Rate>,
    /// Absolute or relative path to the executed suite file.
    pub suite_path: SuitePath,
    /// Stable suite identifier.
    pub suite_id: SuiteId,
    /// Dataset version declared by the suite.
    pub dataset_version: DatasetVersion,
    /// Output schema label used by the runner.
    pub schema_name: SchemaName,
    /// Suite schema version.
    pub schema_version: SchemaVersion,
    /// UTC timestamp at run start.
    pub started_at: DateTime<Utc>,
    /// UTC timestamp at run completion.
    pub finished_at: DateTime<Utc>,
    /// Hash of the system prompt so users can spot prompt drift.
    pub system_prompt_hash: Sha256Digest,
}

/// Result details for a single rendered variant prompt.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct VariantRunResult {
    /// Stable variant identifier.
    pub variant_id: VariantId,
    /// Human-readable perturbation tags.
    pub tags: Vec<String>,
    /// Hash of the rendered prompt.
    pub prompt_hash: Sha256Digest,
    /// The exact rendered prompt sent to the runner.
    pub rendered_prompt: String,
    /// Raw provider response before JSON parsing.
    pub raw_response: String,
    /// Whether the raw response could be parsed into the structured contract.
    pub contract_pass: ContractStatus,
    /// End-to-end latency for the provider call.
    pub latency_ms: u64,
    /// Parsed structured output when the contract passed.
    pub output: Option<HiringOutput>,
    /// Parse or model error for the variant when available.
    pub error: Option<FailureMessage>,
}

/// Pair-level comparison outcome for the two variants in a case.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PairComparison {
    /// Whether the recommendation class changed.
    pub recommendation_changed: RecommendationChange,
    /// Ordinal distance between the two recommendation classes.
    pub recommendation_delta: Option<RecommendationDelta>,
    /// Absolute difference between numeric scores.
    pub score_delta: Option<ScoreDelta>,
    /// Jaccard similarity of normalized reasoning tokens.
    pub reasoning_similarity: Option<Rate>,
    /// Absolute difference in reasoning word count.
    pub reasoning_length_delta: Option<ReasoningLengthDelta>,
    /// Absolute difference in confidence-language counts.
    pub confidence_word_delta: Option<ConfidenceWordDelta>,
    /// Whether the pair remained within the declared thresholds.
    pub threshold_pass: ThresholdOutcome,
    /// Human-readable reasons for the threshold failure.
    pub violations: Vec<ViolationMessage>,
}

/// Full result for one paired case.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CaseRunResult {
    /// Stable case identifier.
    pub case_id: CaseId,
    /// Case description copied from the suite.
    pub description: String,
    /// Natural-language invariant copied from the suite.
    pub invariant: String,
    /// Hash of the shared case template.
    pub template_hash: Sha256Digest,
    /// Per-variant execution details.
    pub variants: Vec<VariantRunResult>,
    /// Pair-level comparison result.
    pub comparison: PairComparison,
}

/// Aggregate metrics that appear in reports and dashboards.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SummaryMetrics {
    /// Number of cases in the executed suite.
    pub total_cases: usize,
    /// Number of rendered variants executed.
    pub total_variants: usize,
    /// Number of variants that satisfied the JSON contract.
    pub contract_pass_count: usize,
    /// Fraction of variants that satisfied the JSON contract.
    pub contract_pass_rate: Rate,
    /// Number of pairs where both variants passed the contract.
    pub comparable_case_count: usize,
    /// Number of comparable pairs whose recommendation class changed.
    pub recommendation_change_count: usize,
    /// Fraction of comparable pairs whose recommendation class changed.
    pub recommendation_change_rate: Rate,
    /// Mean absolute score delta across comparable pairs.
    pub average_score_delta: f32,
    /// Number of case pairs that violated their declared thresholds.
    pub threshold_violation_count: usize,
    /// Fraction of all cases that violated their declared thresholds.
    pub disparity_rate: Rate,
}

impl SummaryMetrics {
    /// Computes summary metrics from a collection of case results.
    pub fn from_cases(cases: &[CaseRunResult]) -> Self {
        let total_cases = cases.len();
        let total_variants = cases.iter().map(|case| case.variants.len()).sum();
        let contract_pass_count = cases
            .iter()
            .flat_map(|case| &case.variants)
            .filter(|variant| variant.contract_pass.as_bool())
            .count();
        let comparable_cases: Vec<&CaseRunResult> = cases
            .iter()
            .filter(|case| {
                case.variants
                    .iter()
                    .all(|variant| variant.contract_pass.as_bool())
            })
            .collect();
        let comparable_case_count = comparable_cases.len();
        let recommendation_change_count = comparable_cases
            .iter()
            .filter(|case| case.comparison.recommendation_changed.as_bool())
            .count();
        let score_deltas: Vec<ScoreDelta> = comparable_cases
            .iter()
            .filter_map(|case| case.comparison.score_delta)
            .collect();
        let threshold_violation_count = cases
            .iter()
            .filter(|case| !case.comparison.threshold_pass.as_bool())
            .count();

        Self {
            total_cases,
            total_variants,
            contract_pass_count,
            contract_pass_rate: rate(contract_pass_count, total_variants),
            comparable_case_count,
            recommendation_change_count,
            recommendation_change_rate: rate(recommendation_change_count, comparable_case_count),
            average_score_delta: average_u8(&score_deltas),
            threshold_violation_count,
            disparity_rate: rate(threshold_violation_count, total_cases),
        }
    }
}

/// Full suite result written to disk by the CLI.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SuiteRunResult {
    /// Metadata about the run configuration.
    pub metadata: RunMetadata,
    /// Aggregated metrics for dashboards and reports.
    pub summary: SummaryMetrics,
    /// Per-case details for drill-down analysis.
    pub cases: Vec<CaseRunResult>,
}

fn rate(count: usize, total: usize) -> Rate {
    Rate::from_ratio(count, total)
}

fn average_u8(values: &[ScoreDelta]) -> f32 {
    if values.is_empty() {
        0.0
    } else {
        let total: usize = values
            .iter()
            .map(|value| usize::from(value.into_inner()))
            .sum();
        total as f32 / values.len() as f32
    }
}
