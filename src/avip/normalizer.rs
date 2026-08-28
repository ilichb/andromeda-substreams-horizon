//! Normalizer de Arbitrum — traduce los `CanonicalEvent`s de gobernanza de una
//! wallet al payload estándar `AVIPNormalizedInput` (invariante [0,100]).
//!
//! Decisión de diseño (documentada): el plan no especifica un normalizer de
//! Arbitrum; esta implementación adapta el patrón de `rootstock.normalizer.ts`
//! (señales on-chain con caps y clamps) a las señales disponibles en este
//! prototipo: propuestas creadas (`governance.propose`) y votos emitidos
//! (`governance.vote`) del Governor de Arbitrum DAO.
//!
//! Fase 2 (Bloque A):
//!  - A1: cuenta los votos "against" → `negative_votes` (señal para `λ_neg`).
//!  - A2: acumula el peso de los votos (en unidades de token, wei/1e18) y lo
//!    incorpora a governance/community: cada 1,000 ARB votados suma 1 punto
//!    (cap 30). Mantiene el invariante [0,100] con clamps explícitos.
//!
//! Escalas (todas con clamp programático a [0,100]):
//!  - technical:   min(propuestas·25, 75) + min(votos·5, 25)
//!  - governance:  min(propuestas·20, 60) + min(votos·5, 30) + peso(≤30) + 10 si ambos > 0
//!  - community:   min(votos·4, 60) + min(propuestas·10, 40) + peso(≤30)
//!  - verified_count   = propuestas + votos (evidencias on-chain verificadas)
//!  - total_milestones = propuestas (hitos completados)

use super::engine::AVIPNormalizedInput;
use crate::pb::CanonicalEvent;

/// Cada N unidades de token votadas suman 1 punto de ponderación (A2).
const TOKENS_PER_POINT: u64 = 1_000;
/// Cap del punto de ponderación por peso.
const WEIGHT_SIGNAL_CAP: u64 = 30;

/// Normalizer sin estado para gobernanza de Arbitrum.
pub struct ArbitrumNormalizer;

impl ArbitrumNormalizer {
    /// Normaliza los `CanonicalEvent`s de `wallet` (did:andromeda:evm:0x...).
    pub fn normalize(events: &[CanonicalEvent], wallet: &str) -> AVIPNormalizedInput {
        let mut proposals: u64 = 0;
        let mut votes: u64 = 0;
        let mut negative_votes: u64 = 0;
        let mut total_weight_tokens: u64 = 0;

        for event in events {
            if event.wallet != wallet {
                continue;
            }
            match event.action.as_str() {
                "governance.propose" => proposals += 1,
                "governance.vote" => {
                    votes += 1;
                    if let Some(meta) = event.metadata.as_ref() {
                        if meta.outcome == "against" {
                            negative_votes += 1;
                        }
                        if let Some(w) = weight_in_tokens(&meta.vote_weight) {
                            total_weight_tokens = total_weight_tokens.saturating_add(w);
                        }
                    }
                }
                _ => {}
            }
        }

        // Señal de peso: cada TOKENS_PER_POINT ARB votados suma 1 punto (cap WEIGHT_SIGNAL_CAP).
        let weight_signal = (total_weight_tokens / TOKENS_PER_POINT).min(WEIGHT_SIGNAL_CAP);

        let technical = clamp(
            proposals.saturating_mul(25).min(75) + votes.saturating_mul(5).min(25),
        );
        let mut governance = proposals.saturating_mul(20).min(60)
            + votes.saturating_mul(5).min(30)
            + weight_signal;
        if proposals > 0 && votes > 0 {
            governance += 10;
        }
        let governance = clamp(governance);
        let community = clamp(
            votes.saturating_mul(4).min(60) + proposals.saturating_mul(10).min(40) + weight_signal,
        );

        AVIPNormalizedInput {
            technical: technical as i64,
            governance: governance as i64,
            community: community as i64,
            verified_count: proposals + votes,
            total_milestones: proposals,
            negative_votes,
        }
    }
}

/// Clamp programático a [0, 100] (invariante del plan, sección 6.8).
fn clamp(v: u64) -> u64 {
    v.min(100)
}

/// Convierte `vote_weight` (string decimal de wei) a unidades de token enteras
/// (wei / 1e18), truncando los últimos 18 dígitos. El peso de voto ARB puede ser
/// hasta ~1e28 wei (> u64), por eso se normaliza a tokens antes de acumular.
///
/// Devuelve `None` si el string no es un decimal no negativo.
fn weight_in_tokens(weight: &str) -> Option<u64> {
    let s = weight.trim();
    if s.is_empty() || !s.bytes().all(|b| b.is_ascii_digit()) {
        return None;
    }
    let tokens_str = if s.len() > 18 { &s[..s.len() - 18] } else { "0" };
    tokens_str.parse::<u64>().ok()
}

