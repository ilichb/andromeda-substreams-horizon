//! Aritmética de punto fijo determinista (bit-a-bit entre Indexadores).
//!
//! Tipo `Q = FixedI64<U40>` de la crate **`substrate-fixed`** 0.6 (fork de `fixed`
//! hecho para runtimes de Substrate/Polkadot). Respaldo documentado en la sección
//! 6.6 del plan: `fixed` 1.31 no expone `exp`/`ln`/`log2` fraccionales, y `cordic`
//! tampoco trae `ln`/`log2`; `substrate-fixed` los integra en `transcendental`.
//!
//! Determinismo: toda la aritmética (incluidas exp/ln/log2) es pura en Rust, sin
//! libm de la plataforma → el mismo input produce los mismos bits en cualquier
//! arquitectura/target (incluido `wasm32-unknown-unknown`). NUNCA usar `f32`/`f64`
//! en el cálculo del score.

use substrate_fixed::types::extra::U40;
use substrate_fixed::FixedI64;
use substrate_fixed::transcendental;

/// Tipo de punto fijo del motor AVIP: 24 bits de parte entera (incl. signo) y
/// 40 bits fraccionales (precisión ~9e-13).
pub type Q = FixedI64<U40>;

/// Cero/uno en punto fijo (fixed 0.5.x no expone constantes `ZERO`/`ONE`).
pub const Q0: Q = Q::from_bits(0);
pub const Q1: Q = Q::from_bits(1 << 40);

/// Segundos por día (para el decay temporal).
pub const SECONDS_PER_DAY: u64 = 86_400;

/// Cota de seguridad para `last_event_days` (evita overflow del rango de Q).
pub const MAX_DAYS: u64 = 1_000_000;

/// `exp` determinista en punto fijo (serie/transcendental de substrate-fixed).
pub fn exp(x: Q) -> Q {
    transcendental::exp::<Q, Q>(x).unwrap_or(Q0)
}

/// `ln` determinista en punto fijo.
pub fn ln(x: Q) -> Q {
    transcendental::ln::<Q, Q>(x).unwrap_or(Q0)
}

/// `log2` determinista en punto fijo (usado en la entropía de Shannon).
pub fn log2(x: Q) -> Q {
    transcendental::log2::<Q, Q>(x).unwrap_or(Q0)
}

/// Días transcurridos entre `eval_ts` (timestamp de evaluación) y `last_event_ts`
/// (timestamp del último evento de la wallet), en punto fijo.
///
/// `last_event_days = (eval_ts - last_event_ts) / 86400` — resolución de día con
/// fracción exacta (sin f64), y clamp a `MAX_DAYS` para robustez programática.
pub fn days_between(eval_ts: u64, last_event_ts: u64) -> Q {
    if eval_ts <= last_event_ts {
        return Q0;
    }
    let delta_secs = eval_ts - last_event_ts;
    let days = (delta_secs / SECONDS_PER_DAY).min(MAX_DAYS);
    let rem = delta_secs % SECONDS_PER_DAY;
    Q::from_num(days as i64) + Q::from_num(rem) / Q::from_num(SECONDS_PER_DAY)
}

/// Redondea a 2 decimales (emula `toFixed(2)` de la versión TS, en punto fijo).
pub fn round_2(x: Q) -> Q {
    (x * Q::from_num(100)).round() / Q::from_num(100)
}

/// Redondea a 3 decimales (emula `toFixed(3)` del anomaly score TS).
pub fn round_3(x: Q) -> Q {
    (x * Q::from_num(1_000)).round() / Q::from_num(1_000)
}

/// Redondea a 4 decimales (emula `toFixed(4)` de la confianza TS).
pub fn round_4(x: Q) -> Q {
    (x * Q::from_num(10_000)).round() / Q::from_num(10_000)
}

/// Clamp programático al invariante `[0, 100]` (sección 6.8 del plan).
pub fn clamp_100(x: Q) -> Q {
    x.max(Q0).min(Q::from_num(100))
}

