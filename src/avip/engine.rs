//! Motor de cálculo AVIP — port en Rust (punto fijo) de `ReputationEngineService`
//! (`reputation-engine.service.ts`, monorepo coreV), con el decay CORREGIDO.
//!
//! Diferencias deliberadas frente al TS (sección 6.7 del plan):
//!  - El TS llama `calculateDimensionScore(x, λ)` SIN `lastEventDays` → `t=0`
//!    siempre → el decay nunca se aplica. Aquí `last_event_days` se calcula con
//!    timestamps reales y se pasa de verdad al decay.
//!  - Aritmética de punto fijo (`Q`), nunca `f32/f64`.
//!
//! Constantes preservadas EXACTAS del Core Paper v3.1 (no cambiar):
//! `LAMBDA_POS = 0.001`, `LAMBDA_NEG = 0.003`, `TECH_WEIGHT = 0.5`,
//! `GOV_WEIGHT = 0.3`, `COM_WEIGHT = 0.2`, `ENTROPY_THRESHOLD = 3.8`,
//! `MIN_CONFIDENCE = 0.1`.

use super::fixed_math::*;

/// Input estándar del motor — replica `AVIPNormalizedInput`
/// (`ecosystem-normalizer.interface.ts`). technical/governance/community en [0,100].
///
/// Fase 2 (Bloque A): se añadió `negative_votes` (votos "against") como señal de
/// evento negativo para activar el decaimiento asimétrico `λ_neg` (A1). La
/// ponderación por `vote_weight` se aplica en el normalizer (los scores de
/// governance/community ya incluyen la magnitud del voto).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct AVIPNormalizedInput {
    pub technical: i64,
    pub governance: i64,
    pub community: i64,
    pub verified_count: u64,
    pub total_milestones: u64,
    /// Votos emitidos "against" (señal de evento negativo → `λ_neg`).
    pub negative_votes: u64,
}

impl AVIPNormalizedInput {
    pub fn new(
        technical: i64,
        governance: i64,
        community: i64,
        verified_count: u64,
        total_milestones: u64,
    ) -> Self {
        Self {
            technical,
            governance,
            community,
            verified_count,
            total_milestones,
            negative_votes: 0,
        }
    }

    /// Establece el número de votos en contra (activa `λ_neg` si > 0).
    pub fn with_negative_votes(mut self, n: u64) -> Self {
        self.negative_votes = n;
        self
    }
}

/// Score AVIP — equivalente a `AVIPScore` de la versión TS.
/// `total/technical/governance/community` en [0,100]; `behavioral_confidence` en [0,1].
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct AVIPScore {
    pub total: Q,
    pub technical: Q,
    pub governance: Q,
    pub community: Q,
    pub behavioral_confidence: Q,
    pub is_anomaly: bool,
    /// Timestamp Unix (segundos) del momento de evaluación (block_timestamp).
    pub decayed_at: u64,
}

/// Motor sin estado.
pub struct ReputationEngine;

impl ReputationEngine {
    pub const LAMBDA_POS: i64 = 1; // 0.001 (base 1000, ver fn lambda_pos)
    pub const LAMBDA_NEG: i64 = 3; // 0.003 (base 1000)
    pub const TECH_WEIGHT: i64 = 5; // 0.5 (base 10)
    pub const GOV_WEIGHT: i64 = 3; // 0.3
    pub const COM_WEIGHT: i64 = 2; // 0.2
    pub const ENTROPY_THRESHOLD: i64 = 38; // 3.8 (base 10)
    pub const MIN_CONFIDENCE: i64 = 1; // 0.1 (base 10)

    fn lambda_pos() -> Q {
        Q::from_num(0.001)
    }

    /// `λ_neg = 0.003` — decaimiento de eventos negativos (3× más rápido que λ_pos).
    /// Usado en Fase 2 (A1) cuando `negative_votes > 0`.
    fn lambda_neg() -> Q {
        Q::from_num(0.003)
    }

    fn tech_weight() -> Q {
        Q::from_num(0.5)
    }

    fn gov_weight() -> Q {
        Q::from_num(0.3)
    }

    fn com_weight() -> Q {
        Q::from_num(0.2)
    }

    fn entropy_threshold() -> Q {
        Q::from_num(3.8)
    }

    /// Constante preservada del Core Paper v3.1 (declarada sin uso activo, igual
    /// que en la versión TS — ver nota de `lambda_neg`).
    #[allow(dead_code)]
    fn min_confidence() -> Q {
        Q::from_num(0.1)
    }

    /// Calcula el AVIPScore de una wallet.
    ///
    /// - `input`: valores normalizados (technical/governance/community en [0,100]).
    /// - `eval_ts`: timestamp Unix del bloque de evaluación (block_timestamp actual).
    /// - `last_event_ts`: timestamp Unix del último evento de la wallet.
    ///
    /// El decay se aplica de verdad: `t = (eval_ts - last_event_ts) / 86400` días.
    pub fn calculate_score(
        input: &AVIPNormalizedInput,
        eval_ts: u64,
        last_event_ts: u64,
    ) -> AVIPScore {
        // 1. Behavioral confidence (sigmoid del anomaly score)
        let anomaly = Self::detect_anomalies(input);
        // El TS usa `parseFloat(anomaly.toFixed(3))`; replicamos ese redondeo.
        let anomaly_rounded = round_3(anomaly);
        let behavioral_confidence = Self::sigmoid(Q::from_num(2) - anomaly_rounded);

        // 2. Decay temporal CORREGIDO (sección 6.7): t real en días.
        //    Fase 2 A1: si hay eventos negativos (votos "against"), governance y
        //    community decaen con λ_neg (3× más rápido) — decay asimétrico real.
        let t_days = days_between(eval_ts, last_event_ts);
        let has_negative = input.negative_votes > 0;

        let technical = clamp_100(Self::calculate_dimension_score(
            Q::from_num(input.technical),
            Self::lambda_pos(),
            t_days,
        ));
        let governance = clamp_100(Self::calculate_dimension_score(
            Q::from_num(input.governance),
            if has_negative { Self::lambda_neg() } else { Self::lambda_pos() },
            t_days,
        ));
        let community = clamp_100(Self::calculate_dimension_score(
            Q::from_num(input.community),
            if has_negative { Self::lambda_neg() } else { Self::lambda_pos() },
            t_days,
        ));

        // 3. Ponderación con confidence AL CUADRADO — fórmula comprometida en la
        // propuesta de mayo/2026 a The Graph Foundation:
        //   TrustScore = (Σ w_d·S_d) · C_behaviour²
        // NOTA (2026-08-30): el motor TS de referencia (y las versiones previas de
        // este motor) NO elevaban al cuadrado — bug heredado del TS, igual que el
        // decay antes de la sección 6.7. Se corrige aquí deliberadamente para ser
        // fiel a la fórmula comprometida, aunque esto diverge del TS de referencia.
        // EFECTO SECUNDARIO: el "piso" efectivo de la contribución de confianza baja
        // de 70% a 49% (0.7² = 0.49), porque el cuadrado se aplica DESPUÉS del piso
        // lineal 0.7 + 0.3·C. Si el piso de 70% era una garantía de diseño buscada,
        // esto la reduce — decisión tomada conscientemente, no un descuido.
        let confidence_factor = Q::from_num(0.7) + Q::from_num(0.3) * behavioral_confidence;
        let confidence_squared = confidence_factor * confidence_factor;

        let base_total = technical * Self::tech_weight()
            + governance * Self::gov_weight()
            + community * Self::com_weight();

        let total = clamp_100(base_total * confidence_squared);

        AVIPScore {
            total: round_2(total),
            technical: round_2(technical),
            governance: round_2(governance),
            community: round_2(community),
            behavioral_confidence: round_4(behavioral_confidence),
            is_anomaly: anomaly_rounded > Self::entropy_threshold(),
            decayed_at: eval_ts,
        }
    }

    /// R(t) = R0 * exp(-λ * t) — decay asimétrico del Core Paper v3.1.
    /// Con `t = 0` el score NO decae (factor 1); con `t` creciente decrece
    /// monótonamente, y `λ_neg > λ_pos` decae 3× más rápido.
    pub fn calculate_dimension_score(base_score: Q, lambda: Q, last_event_days: Q) -> Q {
        let t = last_event_days.max(Q0);
        base_score * exp(-lambda * t)
    }

    /// Entropía de Shannon normalizada → anomaly score en [0, 4].
    /// `H(X) = -Σ p(x)·log2(p(x))`, normalizada por `log2(n)` y escalada ×4.
    fn detect_anomalies(input: &AVIPNormalizedInput) -> Q {
        let mut events: Vec<Q> = Vec::with_capacity(5);
        if input.technical > 0 {
            events.push(Q::from_num(input.technical));
        }
        if input.governance > 0 {
            events.push(Q::from_num(input.governance));
        }
        if input.community > 0 {
            events.push(Q::from_num(input.community));
        }
        if input.verified_count > 0 {
            events.push(Q::from_num(input.verified_count));
        }
        if input.total_milestones > 0 {
            events.push(Q::from_num(input.total_milestones));
        }

        // Default sano cuando no hay eventos
        if events.is_empty() {
            return Q::from_num(2.5);
        }

        let mut total = Q0;
        for e in events.iter() {
            total += *e;
        }
        if total == Q0 {
            return Q::from_num(2.5);
        }

        let mut entropy = Q0;
        for e in events.iter() {
            let p = *e / total;
            if p <= Q0 {
                continue;
            }
            entropy += p * log2(p);
        }
        entropy = -entropy;

        let max_entropy = log2(Q::from_num(events.len() as i64));
        let normalized = if max_entropy > Q0 {
            entropy / max_entropy
        } else {
            Q0
        };

        // anomaly = normalized * 4 (el caller redondea a 3 decimales como el TS)
        normalized * Q::from_num(4)
    }

    /// 1 / (1 + exp(-z)) — sigmoid estándar.
    fn sigmoid(z: Q) -> Q {
        Q1 / (Q1 + exp(-z))
    }
}
