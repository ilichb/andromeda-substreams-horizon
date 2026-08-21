//! Normalizer de Arbitrum — traduce los `CanonicalEvent`s de gobernanza de una
//! wallet al payload estándar `AVIPNormalizedInput` (invariante [0,100]).
//!
//! Decisión de diseño (documentada): el plan no especifica un normalizer de
//! Arbitrum; esta implementación adapta el patrón de `rootstock.normalizer.ts`
//! (señales on-chain con caps y clamps) a las señales disponibles en este
//! prototipo: propuestas creadas (`governance.propose`) y votos emitidos
//! (`governance.vote`) del Governor de Arbitrum DAO.
//!
//! Escalas (todas con clamp programático a [0,100]):
//!  - technical:   min(propuestas·25, 75) + min(votos·5, 25)
//!  - governance:  min(propuestas·20, 60) + min(votos·5, 30) + 10 si ambos > 0
//!  - community:   min(votos·4, 60) + min(propuestas·10, 40)
//!  - verified_count   = propuestas + votos (evidencias on-chain verificadas)
//!  - total_milestones = propuestas (hitos completados)

use super::engine::AVIPNormalizedInput;
use crate::pb::CanonicalEvent;

/// Normalizer sin estado para gobernanza de Arbitrum.
pub struct ArbitrumNormalizer;

impl ArbitrumNormalizer {
    /// Normaliza los `CanonicalEvent`s de `wallet` (did:andromeda:evm:0x...).
    pub fn normalize(events: &[CanonicalEvent], wallet: &str) -> AVIPNormalizedInput {
        let mut proposals: u64 = 0;
        let mut votes: u64 = 0;

        for event in events {
            if event.wallet != wallet {
                continue;
            }
            match event.action.as_str() {
                "governance.propose" => proposals += 1,
                "governance.vote" => votes += 1,
                _ => {}
            }
        }

        let technical = clamp(
            proposals.saturating_mul(25).min(75) + votes.saturating_mul(5).min(25),
        );
        let mut governance = proposals.saturating_mul(20).min(60) + votes.saturating_mul(5).min(30);
        if proposals > 0 && votes > 0 {
            governance += 10;
        }
        let governance = clamp(governance);
        let community = clamp(votes.saturating_mul(4).min(60) + proposals.saturating_mul(10).min(40));

        AVIPNormalizedInput {
            technical: technical as i64,
            governance: governance as i64,
            community: community as i64,
            verified_count: proposals + votes,
            total_milestones: proposals,
        }
    }
}

/// Clamp programático a [0, 100] (invariante del plan, sección 6.8).
fn clamp(v: u64) -> u64 {
    v.min(100)
}
