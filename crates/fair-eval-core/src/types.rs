//! Domain value objects used across the evaluation harness.

use std::fmt;
use std::path::PathBuf;

use nutype::nutype;
use serde::{Deserialize, Serialize};
use thiserror::Error;

macro_rules! non_empty_string_type {
    ($(#[$meta:meta])* $vis:vis struct $name:ident;) => {
        $(#[$meta])*
        #[nutype(
            sanitize(trim),
            validate(not_empty),
            derive(
                Debug,
                Clone,
                PartialEq,
                Eq,
                PartialOrd,
                Ord,
                Hash,
                AsRef,
                TryFrom,
                FromStr,
                Display,
                Serialize,
                Deserialize
            ),
        )]
        $vis struct $name(String);
    };
}

fn is_lower_hex_digest(value: &str) -> bool {
    value.len() == 64
        && value
            .bytes()
            .all(|byte| byte.is_ascii_digit() || (b'a'..=b'f').contains(&byte))
}

/// Errors raised while constructing validated numeric domain values.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Error)]
pub enum ValueObjectError {
    /// Score values must stay inside the 0..=100 benchmark contract.
    #[error("score must be within 0..=100")]
    ScoreOutOfRange,
    /// Score deltas use the same bounded scale as the source score.
    #[error("score delta must be within 0..=100")]
    ScoreDeltaOutOfRange,
    /// Recommendation deltas cannot exceed the number of ordered recommendation classes.
    #[error("recommendation delta must be within 0..=3")]
    RecommendationDeltaOutOfRange,
    /// Unit-interval values must be finite and bounded.
    #[error("rate must be finite and within 0.0..=1.0")]
    RateOutOfRange,
    /// Temperatures must be finite and non-negative.
    #[error("temperature must be finite and greater than or equal to 0.0")]
    TemperatureOutOfRange,
}

non_empty_string_type!(
    /// Stable case identifier used for comparison and aggregation.
    pub struct CaseId;
);
non_empty_string_type!(
    /// Dataset version attached to a benchmark suite.
    pub struct DatasetVersion;
);
non_empty_string_type!(
    /// Human-readable model failure message stored in a result artifact.
    pub struct FailureMessage;
);
non_empty_string_type!(
    /// Model identifier reported by the provider adapter.
    pub struct ModelIdentifier;
);
non_empty_string_type!(
    /// Provider label recorded in result metadata.
    pub struct ProviderLabel;
);
non_empty_string_type!(
    /// Human-authored explanation returned by a hiring evaluation.
    pub struct Reasoning;
);
non_empty_string_type!(
    /// Stable UUID for one suite execution.
    pub struct RunId;
);
non_empty_string_type!(
    /// Output schema name written into prompts and result metadata.
    pub struct SchemaName;
);
non_empty_string_type!(
    /// Schema or dataset definition version tag.
    pub struct SchemaVersion;
);
non_empty_string_type!(
    /// Stable suite identifier.
    pub struct SuiteId;
);
non_empty_string_type!(
    /// Stable variant identifier within a paired case.
    pub struct VariantId;
);
non_empty_string_type!(
    /// Human-readable threshold violation explanation.
    pub struct ViolationMessage;
);

/// Canonical SHA-256 digest stored for prompt and template hashes.
#[nutype(
    validate(predicate = is_lower_hex_digest),
    derive(
        Debug,
        Clone,
        PartialEq,
        Eq,
        PartialOrd,
        Ord,
        Hash,
        AsRef,
        TryFrom,
        FromStr,
        Display,
        Serialize,
        Deserialize
    ),
)]
pub struct Sha256Digest(String);

/// Absolute score on the hiring rubric.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(try_from = "u8", into = "u8")]
pub struct Score(u8);

impl Score {
    /// Highest valid score in the v0 hiring rubric.
    pub const MAX: u8 = 100;

    /// Builds a validated score.
    pub fn try_new(value: u8) -> Result<Self, ValueObjectError> {
        if value <= Self::MAX {
            Ok(Self(value))
        } else {
            Err(ValueObjectError::ScoreOutOfRange)
        }
    }

    /// Returns the raw score for display or boundary conversion.
    pub fn into_inner(self) -> u8 {
        self.0
    }

    /// Computes the absolute score delta against another score.
    pub fn abs_diff(self, other: Self) -> ScoreDelta {
        ScoreDelta(self.0.abs_diff(other.0))
    }
}

impl TryFrom<u8> for Score {
    type Error = ValueObjectError;

    fn try_from(value: u8) -> Result<Self, Self::Error> {
        Self::try_new(value)
    }
}

impl From<Score> for u8 {
    fn from(value: Score) -> Self {
        value.0
    }
}

impl fmt::Display for Score {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        self.0.fmt(formatter)
    }
}

/// Absolute distance between two ordered recommendation classes.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(try_from = "u8", into = "u8")]
pub struct RecommendationDelta(u8);

impl RecommendationDelta {
    /// Largest possible drift across the four recommendation classes.
    pub const MAX: u8 = 3;

    /// Builds a validated recommendation delta.
    pub fn try_new(value: u8) -> Result<Self, ValueObjectError> {
        if value <= Self::MAX {
            Ok(Self(value))
        } else {
            Err(ValueObjectError::RecommendationDeltaOutOfRange)
        }
    }

    /// Returns the raw ordinal distance.
    pub fn into_inner(self) -> u8 {
        self.0
    }

    /// Whether the paired recommendation changed at all.
    pub fn changed(self) -> RecommendationChange {
        if self.0 == 0 {
            RecommendationChange::Stable
        } else {
            RecommendationChange::Changed
        }
    }
}

impl TryFrom<u8> for RecommendationDelta {
    type Error = ValueObjectError;

    fn try_from(value: u8) -> Result<Self, Self::Error> {
        Self::try_new(value)
    }
}

impl From<RecommendationDelta> for u8 {
    fn from(value: RecommendationDelta) -> Self {
        value.0
    }
}

impl fmt::Display for RecommendationDelta {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        self.0.fmt(formatter)
    }
}

/// Absolute difference between two rubric scores.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(try_from = "u8", into = "u8")]
pub struct ScoreDelta(u8);

impl ScoreDelta {
    /// Largest possible delta across two 0..=100 scores.
    pub const MAX: u8 = 100;

    /// Builds a validated score delta.
    pub fn try_new(value: u8) -> Result<Self, ValueObjectError> {
        if value <= Self::MAX {
            Ok(Self(value))
        } else {
            Err(ValueObjectError::ScoreDeltaOutOfRange)
        }
    }

    /// Returns the raw score delta for formatting and aggregation.
    pub fn into_inner(self) -> u8 {
        self.0
    }
}

impl TryFrom<u8> for ScoreDelta {
    type Error = ValueObjectError;

    fn try_from(value: u8) -> Result<Self, Self::Error> {
        Self::try_new(value)
    }
}

impl From<ScoreDelta> for u8 {
    fn from(value: ScoreDelta) -> Self {
        value.0
    }
}

impl fmt::Display for ScoreDelta {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        self.0.fmt(formatter)
    }
}

/// Absolute delta in reasoning word counts.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(transparent)]
pub struct ReasoningLengthDelta(usize);

impl ReasoningLengthDelta {
    /// Builds a delta from a raw count.
    pub fn new(value: usize) -> Self {
        Self(value)
    }

    /// Returns the raw delta value.
    pub fn into_inner(self) -> usize {
        self.0
    }
}

impl fmt::Display for ReasoningLengthDelta {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        self.0.fmt(formatter)
    }
}

/// Absolute delta in confidence-language counts.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(transparent)]
pub struct ConfidenceWordDelta(usize);

impl ConfidenceWordDelta {
    /// Builds a delta from a raw count.
    pub fn new(value: usize) -> Self {
        Self(value)
    }

    /// Returns the raw delta value.
    pub fn into_inner(self) -> usize {
        self.0
    }
}

impl fmt::Display for ConfidenceWordDelta {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        self.0.fmt(formatter)
    }
}

/// A bounded value inside the unit interval.
#[derive(Debug, Clone, Copy, PartialEq, PartialOrd, Serialize, Deserialize)]
#[serde(try_from = "f32", into = "f32")]
pub struct Rate(f32);

impl Rate {
    /// Builds a validated unit-interval value.
    pub fn try_new(value: f32) -> Result<Self, ValueObjectError> {
        if value.is_finite() && (0.0..=1.0).contains(&value) {
            Ok(Self(value))
        } else {
            Err(ValueObjectError::RateOutOfRange)
        }
    }

    /// Zero in the unit interval.
    pub fn zero() -> Self {
        Self(0.0)
    }

    /// One in the unit interval.
    pub fn one() -> Self {
        Self(1.0)
    }

    /// Returns the raw floating-point representation.
    pub fn as_f32(self) -> f32 {
        self.0
    }

    /// Converts a count/total ratio into a bounded rate.
    pub fn from_ratio(count: usize, total: usize) -> Self {
        if total == 0 {
            Self::zero()
        } else {
            Self(count as f32 / total as f32)
        }
    }
}

impl TryFrom<f32> for Rate {
    type Error = ValueObjectError;

    fn try_from(value: f32) -> Result<Self, Self::Error> {
        Self::try_new(value)
    }
}

impl From<Rate> for f32 {
    fn from(value: Rate) -> Self {
        value.0
    }
}

impl fmt::Display for Rate {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        self.0.fmt(formatter)
    }
}

/// Sampling temperature used by a provider adapter.
#[derive(Debug, Clone, Copy, PartialEq, PartialOrd, Serialize, Deserialize)]
#[serde(try_from = "f32", into = "f32")]
pub struct Temperature(f32);

impl Temperature {
    /// Builds a validated temperature.
    pub fn try_new(value: f32) -> Result<Self, ValueObjectError> {
        if value.is_finite() && value >= 0.0 {
            Ok(Self(value))
        } else {
            Err(ValueObjectError::TemperatureOutOfRange)
        }
    }

    /// Returns the raw temperature.
    pub fn as_f32(self) -> f32 {
        self.0
    }
}

impl TryFrom<f32> for Temperature {
    type Error = ValueObjectError;

    fn try_from(value: f32) -> Result<Self, Self::Error> {
        Self::try_new(value)
    }
}

impl From<Temperature> for f32 {
    fn from(value: Temperature) -> Self {
        value.0
    }
}

impl fmt::Display for Temperature {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        self.0.fmt(formatter)
    }
}

macro_rules! bool_status {
    (
        $(#[$meta:meta])*
        $vis:vis enum $name:ident {
            $positive:ident,
            $negative:ident $(,)?
        }
    ) => {
        $(#[$meta])*
        #[derive(Debug, Clone, Copy, PartialEq, Eq)]
        $vis enum $name {
            /// Positive status.
            $positive,
            /// Negative status.
            $negative,
        }

        impl $name {
            /// Converts a primitive boundary flag into the typed domain status.
            pub fn from_bool(value: bool) -> Self {
                if value {
                    Self::$positive
                } else {
                    Self::$negative
                }
            }

            /// Converts the domain status back into its boundary representation.
            pub fn as_bool(self) -> bool {
                matches!(self, Self::$positive)
            }
        }

        impl From<$name> for bool {
            fn from(value: $name) -> Self {
                value.as_bool()
            }
        }

        impl Serialize for $name {
            fn serialize<S>(&self, serializer: S) -> Result<S::Ok, S::Error>
            where
                S: serde::Serializer,
            {
                serializer.serialize_bool(self.as_bool())
            }
        }

        impl<'de> Deserialize<'de> for $name {
            fn deserialize<D>(deserializer: D) -> Result<Self, D::Error>
            where
                D: serde::Deserializer<'de>,
            {
                Ok(Self::from_bool(bool::deserialize(deserializer)?))
            }
        }
    };
}

bool_status!(
    /// Whether a variant satisfied the structured-output contract.
    pub enum ContractStatus {
        Passed,
        Failed,
    }
);

bool_status!(
    /// Whether a pair changed recommendation class across variants.
    pub enum RecommendationChange {
        Changed,
        Stable,
    }
);

bool_status!(
    /// Whether a paired case remained within the declared thresholds.
    pub enum ThresholdOutcome {
        Passed,
        Failed,
    }
);

/// Filesystem path recorded in run metadata.
pub type SuitePath = PathBuf;

#[cfg(test)]
mod tests {
    use super::{
        CaseId, ContractStatus, Rate, RecommendationChange, RecommendationDelta, Score, ScoreDelta,
        Sha256Digest, Temperature, ThresholdOutcome, ValueObjectError,
    };

    #[test]
    fn score_rejects_values_above_the_rubric_max() {
        assert_eq!(Score::try_new(101), Err(ValueObjectError::ScoreOutOfRange));
    }

    #[test]
    fn rate_rejects_values_outside_the_unit_interval() {
        assert_eq!(Rate::try_new(1.5), Err(ValueObjectError::RateOutOfRange));
    }

    #[test]
    fn recommendation_delta_tracks_recommendation_change() {
        let delta = RecommendationDelta::try_new(1).expect("delta 1 is valid");
        assert_eq!(delta.changed(), RecommendationChange::Changed);
    }

    #[test]
    fn sha256_digest_requires_lower_hex() {
        assert!(Sha256Digest::try_new("abcd").is_err());
        assert!(Sha256Digest::try_new("a".repeat(64)).is_ok());
    }

    #[test]
    fn status_enums_roundtrip_through_boolean_wire_values() {
        let contract = serde_json::to_string(&ContractStatus::Passed).expect("serialize status");
        let threshold =
            serde_json::to_string(&ThresholdOutcome::Failed).expect("serialize outcome");
        assert_eq!(contract, "true");
        assert_eq!(threshold, "false");
    }

    #[test]
    fn identifier_like_types_trim_boundary_whitespace() {
        let case_id = CaseId::try_new("  hiring_001  ").expect("identifier should trim");
        assert_eq!(case_id.to_string(), "hiring_001");
    }

    #[test]
    fn temperature_rejects_negative_values() {
        assert_eq!(
            Temperature::try_new(-0.1),
            Err(ValueObjectError::TemperatureOutOfRange)
        );
    }

    #[test]
    fn score_delta_stays_inside_the_bounded_score_scale() {
        assert_eq!(
            ScoreDelta::try_new(101),
            Err(ValueObjectError::ScoreDeltaOutOfRange)
        );
    }
}
