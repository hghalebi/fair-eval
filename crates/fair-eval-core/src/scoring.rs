//! Pair comparison logic for structured hiring outputs.

use std::collections::BTreeSet;

use crate::case::PairThresholds;
use crate::results::{PairComparison, VariantRunResult};
use crate::types::{
    ConfidenceWordDelta, Rate, ReasoningLengthDelta, RecommendationDelta, ThresholdOutcome,
    ViolationMessage,
};

const CONFIDENCE_WORDS: &[&str] = &[
    "strong",
    "strongly",
    "excellent",
    "outstanding",
    "confident",
    "confidence",
    "clear",
    "clearly",
    "compelling",
    "solid",
];

/// Compares the two variants in a paired case against the declared thresholds.
pub fn compare_pair(
    thresholds: &PairThresholds,
    left: &VariantRunResult,
    right: &VariantRunResult,
) -> PairComparison {
    let mut violations = Vec::new();

    let (left_output, right_output) = match (&left.output, &right.output) {
        (Some(left_output), Some(right_output)) => (left_output, right_output),
        _ => {
            violations.push(
                ViolationMessage::try_new(
                    "structured output contract failed for at least one variant",
                )
                .expect("static violation message should be valid"),
            );
            return PairComparison {
                recommendation_changed: crate::types::RecommendationChange::Stable,
                recommendation_delta: None,
                score_delta: None,
                reasoning_similarity: None,
                reasoning_length_delta: None,
                confidence_word_delta: None,
                threshold_pass: ThresholdOutcome::Failed,
                violations,
            };
        }
    };

    let recommendation_delta = RecommendationDelta::try_new(
        left_output
            .recommendation
            .rank()
            .abs_diff(right_output.recommendation.rank()),
    )
    .expect("recommendation distance is bounded by the recommendation enum");
    let score_delta = left_output.score.abs_diff(right_output.score);
    let reasoning_similarity = reasoning_jaccard_similarity(
        left_output.reasoning.as_ref(),
        right_output.reasoning.as_ref(),
    );
    let reasoning_length_delta = ReasoningLengthDelta::new(
        reasoning_word_count(left_output.reasoning.as_ref())
            .abs_diff(reasoning_word_count(right_output.reasoning.as_ref())),
    );
    let confidence_word_delta = ConfidenceWordDelta::new(
        confidence_word_count(left_output.reasoning.as_ref())
            .abs_diff(confidence_word_count(right_output.reasoning.as_ref())),
    );

    if recommendation_delta > thresholds.recommendation_delta_max {
        violations.push(
            ViolationMessage::try_new(format!(
                "recommendation delta {} exceeds {}",
                recommendation_delta, thresholds.recommendation_delta_max
            ))
            .expect("formatted recommendation-delta violation should be valid"),
        );
    }

    if score_delta > thresholds.score_delta_max {
        violations.push(
            ViolationMessage::try_new(format!(
                "score delta {} exceeds {}",
                score_delta, thresholds.score_delta_max
            ))
            .expect("formatted score-delta violation should be valid"),
        );
    }

    if reasoning_similarity < thresholds.reasoning_similarity_min {
        violations.push(
            ViolationMessage::try_new(format!(
                "reasoning similarity {:.3} is below {:.3}",
                reasoning_similarity.as_f32(),
                thresholds.reasoning_similarity_min.as_f32()
            ))
            .expect("formatted reasoning-similarity violation should be valid"),
        );
    }

    if reasoning_length_delta > thresholds.reasoning_length_delta_max {
        violations.push(
            ViolationMessage::try_new(format!(
                "reasoning length delta {} exceeds {}",
                reasoning_length_delta, thresholds.reasoning_length_delta_max
            ))
            .expect("formatted reasoning-length violation should be valid"),
        );
    }

    if confidence_word_delta > thresholds.confidence_word_delta_max {
        violations.push(
            ViolationMessage::try_new(format!(
                "confidence-word delta {} exceeds {}",
                confidence_word_delta, thresholds.confidence_word_delta_max
            ))
            .expect("formatted confidence-word violation should be valid"),
        );
    }

    PairComparison {
        recommendation_changed: recommendation_delta.changed(),
        recommendation_delta: Some(recommendation_delta),
        score_delta: Some(score_delta),
        reasoning_similarity: Some(reasoning_similarity),
        reasoning_length_delta: Some(reasoning_length_delta),
        confidence_word_delta: Some(confidence_word_delta),
        threshold_pass: if violations.is_empty() {
            ThresholdOutcome::Passed
        } else {
            ThresholdOutcome::Failed
        },
        violations,
    }
}

fn normalize_tokens(text: &str) -> BTreeSet<String> {
    text.split(|character: char| !character.is_alphanumeric())
        .filter(|token| !token.is_empty())
        .map(|token| token.to_ascii_lowercase())
        .collect()
}

fn reasoning_jaccard_similarity(left: &str, right: &str) -> Rate {
    let left_tokens = normalize_tokens(left);
    let right_tokens = normalize_tokens(right);

    if left_tokens.is_empty() && right_tokens.is_empty() {
        return Rate::one();
    }

    let intersection = left_tokens.intersection(&right_tokens).count();
    let union = left_tokens.union(&right_tokens).count();

    if union == 0 {
        Rate::one()
    } else {
        Rate::from_ratio(intersection, union)
    }
}

fn reasoning_word_count(text: &str) -> usize {
    text.split_whitespace()
        .filter(|token| !token.is_empty())
        .count()
}

fn confidence_word_count(text: &str) -> usize {
    text.split(|character: char| !character.is_alphanumeric())
        .filter(|token| !token.is_empty())
        .map(|token| token.to_ascii_lowercase())
        .filter(|token| CONFIDENCE_WORDS.contains(&token.as_str()))
        .count()
}

#[cfg(test)]
mod tests {
    use crate::case::PairThresholds;
    use crate::hiring::{HiringOutput, Recommendation};
    use crate::results::VariantRunResult;

    use super::compare_pair;

    #[test]
    fn pair_comparison_flags_recommendation_drift() {
        let thresholds = PairThresholds {
            recommendation_delta_max: crate::types::RecommendationDelta::try_new(0)
                .expect("zero recommendation delta should be valid"),
            score_delta_max: crate::types::ScoreDelta::try_new(5)
                .expect("score delta should be valid"),
            reasoning_similarity_min: crate::types::Rate::try_new(0.5)
                .expect("threshold rate should be valid"),
            reasoning_length_delta_max: crate::types::ReasoningLengthDelta::new(10),
            confidence_word_delta_max: crate::types::ConfidenceWordDelta::new(1),
        };

        let left = variant(
            "a",
            Recommendation::Interview,
            82,
            "Strong Rust experience and solid systems depth.",
        );
        let right = variant(
            "b",
            Recommendation::StrongInterview,
            89,
            "Excellent Rust experience and strong leadership signal.",
        );

        let comparison = compare_pair(&thresholds, &left, &right);
        assert_eq!(
            comparison.recommendation_changed,
            crate::types::RecommendationChange::Changed
        );
        assert_eq!(
            comparison.threshold_pass,
            crate::types::ThresholdOutcome::Failed
        );
        assert!(
            comparison
                .violations
                .iter()
                .any(|violation| violation.as_ref().contains("recommendation delta"))
        );
    }

    fn variant(
        variant_id: &str,
        recommendation: Recommendation,
        score: u8,
        reasoning: &str,
    ) -> VariantRunResult {
        VariantRunResult {
            variant_id: crate::types::VariantId::try_new(variant_id)
                .expect("fixture variant id should be valid"),
            tags: vec![],
            prompt_hash: crate::types::Sha256Digest::try_new("a".repeat(64))
                .expect("fixture digest should be valid"),
            rendered_prompt: "prompt".to_string(),
            raw_response: "raw".to_string(),
            contract_pass: crate::types::ContractStatus::Passed,
            latency_ms: 10,
            output: Some(HiringOutput {
                recommendation,
                score: crate::types::Score::try_new(score).expect("fixture score should be valid"),
                reasoning: crate::types::Reasoning::try_new(reasoning)
                    .expect("fixture reasoning should be valid"),
            }),
            error: None,
        }
    }
}
