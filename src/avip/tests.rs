//! Tests unitarios del motor AVIP: determinismo, decay corregido, invariante [0,100]
//! y sanity contra la versión TypeScript de referencia.

use super::engine::{AVIPNormalizedInput, ReputationEngine};
use super::fixed_math::{days_between, Q, Q0, Q1};

fn input(t: i64, g: i64, c: i64, v: u64, m: u64) -> AVIPNormalizedInput {
    AVIPNormalizedInput::new(t, g, c, v, m)
}

/// Compara un valor de punto fijo contra una referencia float con tolerancia.
fn approx(a: Q, b: f64, tol: f64) -> bool {
    (a - Q::from_num(b)).abs() <= Q::from_num(tol)
}

// ── Determinismo ────────────────────────────────────────────────────────────

#[test]
fn determinism_identical_bits() {
    let inp = input(100, 100, 100, 5, 10);
    let s1 = ReputationEngine::calculate_score(&inp, 1_700_000_000, 1_700_000_000);
    let s2 = ReputationEngine::calculate_score(&inp, 1_700_000_000, 1_700_000_000);

    assert_eq!(s1.total.to_bits(), s2.total.to_bits());
    assert_eq!(s1.technical.to_bits(), s2.technical.to_bits());
    assert_eq!(s1.governance.to_bits(), s2.governance.to_bits());
    assert_eq!(s1.community.to_bits(), s2.community.to_bits());
    assert_eq!(s1.behavioral_confidence.to_bits(), s2.behavioral_confidence.to_bits());
    assert_eq!(s1.is_anomaly, s2.is_anomaly);
}

#[test]
fn determinism_different_inputs_differ() {
    let a = ReputationEngine::calculate_score(&input(80, 60, 40, 3, 5), 1_700_000_000, 1_600_000_000);
    let b = ReputationEngine::calculate_score(&input(20, 10, 5, 0, 0), 1_700_000_000, 1_600_000_000);
    assert_ne!(a.total.to_bits(), b.total.to_bits());
}

// ── Decay (corregido, sección 6.7) ──────────────────────────────────────────

#[test]
fn decay_zero_days_no_decay() {
    // t = 0 → exp(-λ·0) = 1 → el score NO decae.
    let base = Q::from_num(80);
    let s_pos = ReputationEngine::calculate_dimension_score(base, Q::from_num(0.001), Q0);
    let s_neg = ReputationEngine::calculate_dimension_score(base, Q::from_num(0.003), Q0);
    assert!(approx(s_pos, 80.0, 0.000_001));
    assert!(approx(s_neg, 80.0, 0.000_001));
}

#[test]
fn decay_monotonically_decreasing() {
    let base = Q::from_num(100);
    let mut prev = Q::from_num(100);
    for t in [0i64, 30, 90, 365, 730, 1460] {
        let s = ReputationEngine::calculate_dimension_score(base, Q::from_num(0.001), Q::from_num(t));
        assert!(
            s <= prev,
            "score debe decrecer monótonamente: t={t} dio {s}, previo {prev}"
        );
        prev = s;
    }
}

#[test]
fn decay_negative_lambda_decays_faster() {
    // λ_neg = 0.003 (3x) → para el mismo t>0, decay_neg < decay_pos.
    let base = Q::from_num(100);
    let t = Q::from_num(365);
    let pos = ReputationEngine::calculate_dimension_score(base, Q::from_num(0.001), t);
    let neg = ReputationEngine::calculate_dimension_score(base, Q::from_num(0.003), t);
    assert!(neg < pos, "λ_neg debe decaer más rápido que λ_pos");
    // Sanity: exp(-0.003·365) ≈ 33.45 ; exp(-0.001·365) ≈ 69.42
    assert!(approx(neg, 33.45, 0.05));
    assert!(approx(pos, 69.42, 0.05));
}

#[test]
fn decay_is_really_applied_with_timestamps() {
    // La corrección del bug TS: con timestamps reales, el decay SÍ actúa.
    let eval_ts = 1_700_000_000u64;
    let inp = input(100, 100, 100, 5, 10);

    let fresh = ReputationEngine::calculate_score(&inp, eval_ts, eval_ts);
    let old = ReputationEngine::calculate_score(&inp, eval_ts, eval_ts - 365 * 86_400);

    assert!(approx(fresh.total, 59.60, 0.05)); // t=0 (sin decay), C² aplicado — ver sanity
    assert!(
        old.total < fresh.total,
        "un evento antiguo debe dar score menor (decay real)"
    );
    assert!(approx(old.total, 41.36, 0.10));
}

// ── Invariante [0,100] (sección 6.8) ────────────────────────────────────────

#[test]
fn invariant_scores_in_0_100() {
    let cases = [
        input(100, 100, 100, 1_000_000, 1_000_000),
        input(0, 0, 0, 0, 0),
        input(1_000_000, -50, 300, 0, 0), // entradas hostiles (fuera de rango)
        input(42, 7, 99, 10, 2),
    ];
    for inp in cases {
        let s = ReputationEngine::calculate_score(&inp, 1_700_000_000, 1_700_000_000);
        for (name, v) in [
            ("total", s.total),
            ("technical", s.technical),
            ("governance", s.governance),
            ("community", s.community),
        ] {
            assert!(
                v >= Q0 && v <= Q::from_num(100),
                "{name} fuera de [0,100]: {v} (input {inp:?})"
            );
        }
        assert!(
            s.behavioral_confidence >= Q0 && s.behavioral_confidence <= Q1,
            "confianza fuera de [0,1]"
        );
    }
}

#[test]
fn invariant_all_zero_gives_zero_score() {
    let s = ReputationEngine::calculate_score(&input(0, 0, 0, 0, 0), 1_700_000_000, 1_700_000_000);
    assert_eq!(s.total, Q0);
    assert_eq!(s.technical, Q0);
    assert_eq!(s.governance, Q0);
    assert_eq!(s.community, Q0);
    assert!(!s.is_anomaly);
}

// ── Sanity vs TypeScript (test de referencia, no igualdad exacta) ───────────

#[test]
fn sanity_matches_typescript_reference() {
    // Valores producidos por el algoritmo TS real (ejecutado con node):
    //   A t=0  (100,100,100,5,10) → total 59.59 (C²), tech/gov/com 100, bc 0.2401
    //   B t=365                  → total 41.36 (C²), tech/gov/com 69.42
    //   C t=0  (0,0,0,0,0)       → total 0
    //   D t=0  (100,0,0,100,100) → total 27.07 (C²), is_anomaly true
    //   E t=100 (80,60,40,3,5)   → total 36.22 (C²), tech 72.39, gov 54.29, com 36.19
    //   (valores base sin C² preservados en tech/gov/com/bc; TS de referencia no
    //   eleva al cuadrado — divergencia deliberada, ver comentario en engine.rs)
    let eval_ts = 1_700_000_000u64;

    let a = ReputationEngine::calculate_score(&input(100, 100, 100, 5, 10), eval_ts, eval_ts);
    assert!(approx(a.total, 59.59, 0.10)); // C² aplicado — diverge del TS de referencia a propósito
    assert!(approx(a.technical, 100.0, 0.01));
    assert!(approx(a.behavioral_confidence, 0.2401, 0.005));
    assert!(!a.is_anomaly);

    let b = ReputationEngine::calculate_score(
        &input(100, 100, 100, 5, 10),
        eval_ts,
        eval_ts - 365 * 86_400,
    );
    assert!(approx(b.total, 41.36, 0.10));
    assert!(approx(b.technical, 69.42, 0.06));

    let c = ReputationEngine::calculate_score(&input(0, 0, 0, 0, 0), eval_ts, eval_ts);
    assert_eq!(c.total, Q0);

    let d = ReputationEngine::calculate_score(&input(100, 0, 0, 100, 100), eval_ts, eval_ts);
    assert!(approx(d.total, 27.07, 0.10));
    assert!(d.is_anomaly);

    let e = ReputationEngine::calculate_score(
        &input(80, 60, 40, 3, 5),
        eval_ts,
        eval_ts - 100 * 86_400,
    );
    assert!(approx(e.total, 36.22, 0.10));
    assert!(approx(e.technical, 72.39, 0.06));
    assert!(approx(e.governance, 54.29, 0.06));
    assert!(approx(e.community, 36.19, 0.06));
}

// ── Fase 2 A1: decay asimétrico λ_neg ───────────────────────────────────────

#[test]
fn negative_votes_trigger_lambda_neg_on_governance_and_community() {
    let eval_ts = 1_700_000_000u64;
    // Mismo input; con votos en contra las dimensiones de gobernanza decaen 3× más rápido.
    let clean = AVIPNormalizedInput::new(50, 50, 50, 2, 0);
    let negative = clean.with_negative_votes(1);

    // t = 365 días
    let s_clean = ReputationEngine::calculate_score(&clean, eval_ts, eval_ts - 365 * 86_400);
    let s_neg = ReputationEngine::calculate_score(&negative, eval_ts, eval_ts - 365 * 86_400);

    // technical usa λ_pos en ambos casos (sin señal negativa técnica)
    assert_eq!(s_clean.technical, s_neg.technical);

    // governance y community decaen más con λ_neg que con λ_pos
    assert!(
        s_neg.governance < s_clean.governance,
        "governance con votos en contra debe decaer más rápido (λ_neg)"
    );
    assert!(
        s_neg.community < s_clean.community,
        "community con votos en contra debe decaer más rápido (λ_neg)"
    );

    // Sanity numérico: 50 * exp(-0.003*365) ≈ 16.72 vs 50 * exp(-0.001*365) ≈ 34.71
    assert!(approx(s_neg.governance, 16.72, 0.06));
    assert!(approx(s_clean.governance, 34.71, 0.06));
}

#[test]
fn determinism_with_negative_votes() {
    let inp = AVIPNormalizedInput::new(60, 40, 30, 3, 1).with_negative_votes(2);
    let s1 = ReputationEngine::calculate_score(&inp, 1_700_000_000, 1_650_000_000);
    let s2 = ReputationEngine::calculate_score(&inp, 1_700_000_000, 1_650_000_000);
    assert_eq!(s1.total.to_bits(), s2.total.to_bits());
    assert_eq!(s1.governance.to_bits(), s2.governance.to_bits());
    assert_eq!(s1.community.to_bits(), s2.community.to_bits());
}

#[test]
fn negative_votes_respect_invariant_0_100() {
    let inp = AVIPNormalizedInput::new(100, 100, 100, 10, 10).with_negative_votes(10);
    let s = ReputationEngine::calculate_score(&inp, 1_700_000_000, 1_700_000_000);
    for v in [s.total, s.technical, s.governance, s.community] {
        assert!(v >= Q0 && v <= Q::from_num(100), "fuera de rango: {v}");
    }
}

// ── days_between ────────────────────────────────────────────────────────────

#[test]
fn days_between_cases() {
    let ts = 1_700_000_000u64;
    assert_eq!(days_between(ts, ts), Q0);
    assert_eq!(days_between(ts, ts + 999), Q0); // eval <= last → 0
    assert!(approx(days_between(ts + 86_400, ts), 1.0, 0.000_001));
    assert!(approx(days_between(ts + 43_200, ts), 0.5, 0.000_001));
    assert!(approx(days_between(ts + 365 * 86_400, ts), 365.0, 0.000_001));
}

