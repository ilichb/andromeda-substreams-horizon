//! Event-based AVIP-SPEC 1.0 reference evaluator.
//!
//! This module exists to prove that Rust and TypeScript implement the same
//! semantics. The production Substreams engine is still the fixed-point
//! aggregate evaluator in `engine.rs`; porting this reference to fixed point is
//! a separate step. It uses f64 deliberately, for conformance, not for proof.

use std::collections::{BTreeMap, HashSet};

#[derive(Debug, Clone)]
pub struct Event {
    pub id: String,
    pub timestamp: f64,
    pub dimension: String,
    pub weight: f64,
    pub confidence: f64,
    /// +1 positive, -1 negative.
    pub valence: i8,
}

#[derive(Debug, Clone)]
pub struct Config {
    pub lambda_pos: f64,
    pub lambda_neg: f64,
    pub max_age_days: f64,
    pub saturation_k: f64,
    pub confidence_gamma: f64,
    pub entropy_bins: usize,
    pub min_events_for_entropy: usize,
    pub dimension_weights: BTreeMap<String, f64>,
}

impl Default for Config {
    fn default() -> Self {
        let mut weights = BTreeMap::new();
        weights.insert("technical".to_string(), 0.5);
        weights.insert("governance".to_string(), 0.3);
        weights.insert("community".to_string(), 0.2);
        Self {
            lambda_pos: 0.001,
            lambda_neg: 0.003,
            max_age_days: 3650.0,
            saturation_k: 25.0,
            confidence_gamma: 2.0,
            entropy_bins: 12,
            min_events_for_entropy: 3,
            dimension_weights: weights,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum EntropyStatus {
    Ok,
    Insufficient,
}

impl EntropyStatus {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Ok => "ok",
            Self::Insufficient => "insufficient",
        }
    }
}

#[derive(Debug, Clone, Default)]
pub struct Ignored {
    pub duplicate_ids: u64,
    pub too_old: u64,
    pub unknown_dimension: u64,
}

#[derive(Debug, Clone)]
pub struct DimensionResult {
    pub positive_evidence: f64,
    pub negative_penalty: f64,
    pub score: f64,
}

#[derive(Debug, Clone)]
pub struct Evaluation {
    pub score: f64,
    pub base_score: f64,
    pub dimensions: BTreeMap<String, DimensionResult>,
    pub entropy_bits: f64,
    pub entropy_normalized: f64,
    pub behavioral_confidence: f64,
    pub entropy_status: EntropyStatus,
    pub data_status: String,
    pub accepted_events: usize,
    pub ignored: Ignored,
}

fn round_to(value: f64, digits: u32) -> f64 {
    let factor = 10f64.powi(digits as i32);
    (value * factor).round() / factor
}

fn sigmoid(x: f64) -> f64 {
    if x >= 0.0 {
        let z = (-x).exp();
        1.0 / (1.0 + z)
    } else {
        let z = x.exp();
        z / (1.0 + z)
    }
}

fn entropy(events: &[(Event, f64)], config: &Config) -> (f64, f64, f64, EntropyStatus) {
    let mut timestamps: Vec<f64> = events.iter().map(|(event, _)| event.timestamp).collect();
    timestamps.sort_by(|a, b| a.partial_cmp(b).unwrap_or(std::cmp::Ordering::Equal));
    let mut intervals = Vec::new();
    for pair in timestamps.windows(2) {
        let delta = pair[1] - pair[0];
        if delta > 0.0 {
            intervals.push(delta);
        }
    }
    if intervals.len() < config.min_events_for_entropy.saturating_sub(1) {
        return (0.0, 0.0, 0.5, EntropyStatus::Insufficient);
    }

    let bins = config.entropy_bins;
    let low = 1.0f64;
    let high = 30.0 * 86400.0;
    let ratio = high / low;
    let mut counts = vec![0usize; bins];
    for interval in intervals {
        let index = if interval <= low {
            0
        } else if interval >= high {
            bins - 1
        } else {
            (((interval / low).ln() / ratio.ln()) * bins as f64).floor() as usize
        };
        counts[index.min(bins - 1)] += 1;
    }

    let smoothed: Vec<f64> = counts.iter().map(|count| *count as f64 + 1.0).collect();
    let total: f64 = smoothed.iter().sum();
    let entropy = -smoothed
        .iter()
        .map(|count| {
            let p = count / total;
            p * p.log2()
        })
        .sum::<f64>();
    let normalized = if bins > 1 {
        entropy / (bins as f64).log2()
    } else {
        0.0
    };
    (
        entropy,
        normalized,
        sigmoid(3.0 * normalized - 2.0),
        EntropyStatus::Ok,
    )
}

pub fn evaluate(
    evaluation_time: f64,
    events: &[Event],
    config: &Config,
) -> Result<Evaluation, String> {
    if !evaluation_time.is_finite() {
        return Err("evaluation_time must be finite".to_string());
    }

    let mut accepted: Vec<(Event, f64)> = Vec::new();
    let mut seen = HashSet::new();
    let mut ignored = Ignored::default();

    for event in events {
        if event.id.is_empty() {
            return Err("event id must be non-empty".to_string());
        }
        if seen.contains(&event.id) {
            ignored.duplicate_ids += 1;
            continue;
        }
        seen.insert(event.id.clone());

        if !event.timestamp.is_finite() {
            return Err(format!("{}: timestamp must be finite", event.id));
        }
        if event.timestamp > evaluation_time {
            return Err(format!("{}: timestamp is in the future", event.id));
        }
        if !config.dimension_weights.contains_key(&event.dimension) {
            ignored.unknown_dimension += 1;
            continue;
        }
        if !event.weight.is_finite() || event.weight <= 0.0 {
            return Err(format!("{}: weight must be positive", event.id));
        }
        if !event.confidence.is_finite() || !(0.0..=1.0).contains(&event.confidence) {
            return Err(format!("{}: confidence must be in [0,1]", event.id));
        }
        if event.valence != 1 && event.valence != -1 {
            return Err(format!("{}: valence must be +1 or -1", event.id));
        }

        let age_days = ((evaluation_time - event.timestamp) / 86400.0).max(0.0);
        if age_days > config.max_age_days {
            ignored.too_old += 1;
            continue;
        }
        accepted.push((event.clone(), age_days));
    }

    let mut dimensions = BTreeMap::new();
    for (dimension, _) in &config.dimension_weights {
        let mut positive = 0.0;
        let mut penalty = 0.0;
        for (event, age_days) in &accepted {
            if &event.dimension != dimension {
                continue;
            }
            let lambda = if event.valence == 1 {
                config.lambda_pos
            } else {
                config.lambda_neg
            };
            let contribution = event.weight
                * event.confidence.powf(config.confidence_gamma)
                * (-lambda * age_days).exp();
            if event.valence == 1 {
                positive += contribution;
            } else {
                penalty += contribution;
            }
        }
        let net = (positive - penalty).max(0.0);
        let raw = if net == 0.0 {
            0.0
        } else {
            100.0 * net / (config.saturation_k + net)
        };
        dimensions.insert(
            dimension.clone(),
            DimensionResult {
                positive_evidence: round_to(positive, 6),
                negative_penalty: round_to(penalty, 6),
                score: round_to(raw.clamp(0.0, 100.0), 6),
            },
        );
    }

    let (entropy_bits, entropy_normalized, behavioral_confidence, entropy_status) =
        entropy(&accepted, config);
    let base_score: f64 = config
        .dimension_weights
        .iter()
        .map(|(dimension, weight)| {
            weight * dimensions.get(dimension).map(|d| d.score).unwrap_or(0.0)
        })
        .sum();
    let confidence_factor = 0.7 + 0.3 * behavioral_confidence;
    let score = (base_score * confidence_factor.powi(2)).clamp(0.0, 100.0);

    Ok(Evaluation {
        score: round_to(score, 2),
        base_score: round_to(base_score, 6),
        dimensions,
        entropy_bits: round_to(entropy_bits, 6),
        entropy_normalized: round_to(entropy_normalized, 6),
        behavioral_confidence: round_to(behavioral_confidence, 6),
        entropy_status,
        data_status: if accepted.len() < config.min_events_for_entropy {
            "insufficient".to_string()
        } else {
            "ok".to_string()
        },
        accepted_events: accepted.len(),
        ignored,
    })
}
