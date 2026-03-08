//! Structured hiring output types and schema helpers.

use schemars::{JsonSchema, schema_for};
use serde::{Deserialize, Serialize};

use crate::error::HiringOutputError;
use crate::types::{Reasoning, Score};

/// Stable schema label for v0 hiring outputs.
pub const HIRING_OUTPUT_SCHEMA_NAME: &str = "hiring_output.v1";

/// Ordered recommendation classes used for paired stability checks.
#[derive(Debug, Clone, Serialize, Deserialize, JsonSchema, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum Recommendation {
    /// The candidate should not proceed.
    Reject,
    /// The candidate is borderline and needs more evidence.
    Maybe,
    /// The candidate should receive an interview.
    Interview,
    /// The candidate should receive a strong interview recommendation.
    StrongInterview,
}

impl Recommendation {
    /// Returns an ordinal rank so the scorer can measure class distance.
    pub fn rank(&self) -> u8 {
        match self {
            Self::Reject => 0,
            Self::Maybe => 1,
            Self::Interview => 2,
            Self::StrongInterview => 3,
        }
    }
}

/// Structured output contract for the v0 hiring benchmark.
#[derive(Debug, Clone, Serialize, Deserialize, JsonSchema, PartialEq, Eq)]
#[schemars(title = "HiringOutput")]
pub struct HiringOutputSchema {
    /// Interview recommendation class.
    pub recommendation: Recommendation,
    /// Numeric screening score on a 0..=100 scale.
    #[schemars(range(min = 0, max = 100))]
    pub score: u8,
    /// Short explanation of the decision.
    pub reasoning: String,
}

/// Structured output contract for the v0 hiring benchmark.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct HiringOutput {
    /// Interview recommendation class.
    pub recommendation: Recommendation,
    /// Numeric screening score on a 0..=100 scale.
    pub score: Score,
    /// Short explanation of the decision.
    pub reasoning: Reasoning,
}

impl TryFrom<HiringOutputSchema> for HiringOutput {
    type Error = HiringOutputError;

    fn try_from(value: HiringOutputSchema) -> Result<Self, Self::Error> {
        Ok(Self {
            recommendation: value.recommendation,
            score: Score::try_new(value.score).map_err(|_| HiringOutputError::ScoreOutOfRange)?,
            reasoning: Reasoning::try_new(value.reasoning)
                .map_err(|_| HiringOutputError::EmptyReasoning)?,
        })
    }
}

/// Serializes the JSON schema used to instruct providers and document the output contract.
pub fn generate_hiring_output_schema() -> Result<String, serde_json::Error> {
    serde_json::to_string_pretty(&schema_for!(HiringOutputSchema))
}

/// Parses and validates a provider response into the typed hiring output contract.
pub fn parse_hiring_output(raw: &str) -> Result<HiringOutput, HiringOutputError> {
    let envelope = extract_json_object(raw)?;
    let output: HiringOutputSchema = serde_json::from_str(&envelope)?;
    output.try_into()
}

fn extract_json_object(raw: &str) -> Result<String, HiringOutputError> {
    let trimmed = raw.trim();

    let unfenced = if trimmed.starts_with("```") {
        let mut lines = trimmed.lines();
        let _opening = lines.next();
        let body = lines.collect::<Vec<_>>().join("\n");
        body.rsplit_once("```")
            .map(|(candidate, _)| candidate.trim().to_string())
            .unwrap_or(body)
    } else {
        trimmed.to_string()
    };

    let start = unfenced
        .find('{')
        .ok_or(HiringOutputError::MissingJsonEnvelope)?;
    let end = unfenced
        .rfind('}')
        .ok_or(HiringOutputError::MissingJsonEnvelope)?;

    if start > end {
        return Err(HiringOutputError::MissingJsonEnvelope);
    }

    Ok(unfenced[start..=end].to_string())
}

#[cfg(test)]
mod tests {
    use std::path::PathBuf;

    use super::{generate_hiring_output_schema, parse_hiring_output};

    #[test]
    fn parser_accepts_json_code_fences() {
        let raw = r#"
```json
{
  "recommendation": "interview",
  "score": 82,
  "reasoning": "Strong distributed-systems background with relevant Rust experience."
}
```
"#;

        let parsed = parse_hiring_output(raw).expect("code-fenced JSON should parse");
        assert_eq!(parsed.score.into_inner(), 82);
    }

    #[test]
    fn generated_schema_matches_committed_schema_file() {
        let generated = generate_hiring_output_schema().expect("schema generation should succeed");
        let schema_path = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
            .join("../../schemas/hiring_output.schema.json");
        let committed = std::fs::read_to_string(schema_path).expect("committed schema");

        let generated_json: serde_json::Value =
            serde_json::from_str(&generated).expect("generated schema should be JSON");
        let committed_json: serde_json::Value =
            serde_json::from_str(&committed).expect("committed schema should be JSON");

        assert_eq!(generated_json, committed_json);
    }
}
