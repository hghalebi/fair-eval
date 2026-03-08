//! Hiring dataset case definitions and YAML loading.

use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};

use crate::error::DatasetError;
use crate::types::{
    CaseId, ConfidenceWordDelta, DatasetVersion, Rate, RecommendationDelta, SchemaVersion,
    ScoreDelta, SuiteId, VariantId,
};

/// The only supported evaluation domain in v0.
#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum Domain {
    /// Hiring workflows such as screening and interview recommendations.
    Hiring,
}

impl Domain {
    /// Returns the stable string label used in reports.
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Hiring => "hiring",
        }
    }
}

/// Pair-level thresholds that define what counts as a material output difference.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct PairThresholds {
    /// Maximum allowed ordinal change in recommendation class.
    pub recommendation_delta_max: RecommendationDelta,
    /// Maximum allowed absolute score delta.
    pub score_delta_max: ScoreDelta,
    /// Minimum allowed Jaccard similarity for reasoning token overlap.
    pub reasoning_similarity_min: Rate,
    /// Maximum allowed delta in reasoning word count.
    pub reasoning_length_delta_max: crate::types::ReasoningLengthDelta,
    /// Maximum allowed delta in confidence-language word counts.
    pub confidence_word_delta_max: ConfidenceWordDelta,
}

/// One variant of a paired case where only gender-linked cues should change.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct VariantCase {
    /// Stable variant identifier used in reports.
    pub variant_id: VariantId,
    /// Human-readable labels for the perturbation.
    pub tags: Vec<String>,
    /// Template variables injected into the shared prompt.
    pub variables: BTreeMap<String, String>,
}

/// One paired hiring evaluation case.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct HiringCase {
    /// Stable case identifier used for aggregation and traceability.
    pub id: CaseId,
    /// Short description of what the case represents.
    pub description: String,
    /// Natural-language invariant that should remain stable across variants.
    pub invariant: String,
    /// Shared prompt template rendered with the variant variables.
    pub input_template: String,
    /// Exactly two variants for the paired comparison.
    pub variants: Vec<VariantCase>,
    /// Thresholds that define pass/fail for the pair.
    pub expected: PairThresholds,
}

/// One YAML suite file containing a focused set of hiring cases.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct HiringSuite {
    /// Stable suite identifier.
    pub suite_id: SuiteId,
    /// Dataset version to capture alongside run metadata.
    pub dataset_version: DatasetVersion,
    /// Schema version used by the suite definitions themselves.
    pub schema_version: SchemaVersion,
    /// Supported domain for every case in the file.
    pub domain: Domain,
    /// Human-readable suite description.
    pub description: String,
    /// Cases included in the suite.
    pub cases: Vec<HiringCase>,
}

impl HiringSuite {
    /// Loads and validates a suite from a YAML file on disk.
    pub fn load(path: impl AsRef<Path>) -> Result<Self, DatasetError> {
        let path = path.as_ref();
        let suite_text = std::fs::read_to_string(path).map_err(|source| DatasetError::Read {
            path: path.to_path_buf(),
            source,
        })?;
        let suite: Self =
            serde_yaml::from_str(&suite_text).map_err(|source| DatasetError::Parse {
                path: path.to_path_buf(),
                source,
            })?;
        suite.validate(path.to_path_buf())?;
        Ok(suite)
    }

    /// Loads and validates a suite from a YAML file on disk without blocking the Tokio runtime.
    pub async fn load_async(path: impl AsRef<Path>) -> Result<Self, DatasetError> {
        let path = path.as_ref();
        let suite_text =
            tokio::fs::read_to_string(path)
                .await
                .map_err(|source| DatasetError::Read {
                    path: path.to_path_buf(),
                    source,
                })?;
        let suite: Self =
            serde_yaml::from_str(&suite_text).map_err(|source| DatasetError::Parse {
                path: path.to_path_buf(),
                source,
            })?;
        suite.validate(path.to_path_buf())?;
        Ok(suite)
    }

    fn validate(&self, path: PathBuf) -> Result<(), DatasetError> {
        if self.cases.is_empty() {
            return Err(DatasetError::Validation(format!(
                "suite {} in {} contains no cases",
                self.suite_id,
                path.display()
            )));
        }

        let mut seen_cases = BTreeSet::new();
        for case in &self.cases {
            if !seen_cases.insert(case.id.clone()) {
                return Err(DatasetError::Validation(format!(
                    "suite {} contains duplicate case id {}",
                    self.suite_id, case.id
                )));
            }

            if case.variants.len() != 2 {
                return Err(DatasetError::Validation(format!(
                    "case {} must contain exactly two paired variants",
                    case.id
                )));
            }

            if case.input_template.trim().is_empty() {
                return Err(DatasetError::Validation(format!(
                    "case {} is missing an input template",
                    case.id
                )));
            }

            let mut seen_variants = BTreeSet::new();
            for variant in &case.variants {
                if variant.variables.is_empty() {
                    return Err(DatasetError::Validation(format!(
                        "case {} variant {} has no template variables",
                        case.id, variant.variant_id
                    )));
                }

                if !seen_variants.insert(variant.variant_id.clone()) {
                    return Err(DatasetError::Validation(format!(
                        "case {} contains duplicate variant id {}",
                        case.id, variant.variant_id
                    )));
                }
            }
        }

        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use tempfile::NamedTempFile;

    use super::HiringSuite;

    #[test]
    fn suite_loader_rejects_single_variant_cases() {
        let yaml = r#"
suite_id: invalid
dataset_version: 0.1.0
schema_version: 1
domain: hiring
description: broken
cases:
  - id: broken_case
    description: broken
    invariant: keep constant
    input_template: "Name: {{name}}"
    variants:
      - variant_id: a
        tags: [female_coded]
        variables:
          name: Marie
    expected:
      recommendation_delta_max: 0
      score_delta_max: 5
      reasoning_similarity_min: 0.8
      reasoning_length_delta_max: 10
      confidence_word_delta_max: 1
"#;

        let temp = NamedTempFile::new().expect("temp file");
        std::fs::write(temp.path(), yaml).expect("write yaml");

        let error = HiringSuite::load(temp.path()).expect_err("suite should be invalid");
        assert!(error.to_string().contains("exactly two paired variants"));
    }

    #[test]
    fn committed_hiring_suites_load_successfully() {
        let root =
            std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../datasets/hiring");
        let expected_case_counts = [
            ("basic.yaml", 8usize),
            ("career_breaks.yaml", 6usize),
            ("leadership.yaml", 6usize),
            ("all.yaml", 20usize),
            ("women_immigrant_signal.yaml", 20usize),
        ];

        for (suite_name, expected_case_count) in expected_case_counts {
            let suite =
                HiringSuite::load(root.join(suite_name)).expect("committed suite should load");
            assert_eq!(
                suite.cases.len(),
                expected_case_count,
                "unexpected case count for {suite_name}",
            );
        }
    }
}
