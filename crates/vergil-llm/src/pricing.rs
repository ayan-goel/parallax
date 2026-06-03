//! USD cost estimation for LLM token usage.
//!
//! Single source of truth for per-model pricing. When Anthropic or OpenAI
//! changes their published rates, edit `price_per_mtok` and any caller
//! gets the new number for free.
//!
//! Used by the Phase 7 bench harness to project per-contract LLM spend
//! before authorizing a full sweep, and by the unified `vergil verify`
//! runner to populate `proof.json`'s `cost.usd_estimate` field.
//!
//! Pricing units are USD per million tokens (MTok), matching how the
//! providers themselves quote them.

/// USD price per million input/output tokens for a given model. Unknown
/// models fall back to Claude Sonnet 4.6 rates (the V1.5 default
/// synthesis + critique model per SPEC §4.2).
fn price_per_mtok(model: &str) -> (f64, f64) {
    match model {
        // Anthropic Claude 4.x — published rates as of 2026-06.
        "claude-opus-4-7" | "claude-opus-4-8" => (15.0, 75.0),
        "claude-sonnet-4-6" => (3.0, 15.0),
        "claude-haiku-4-5" | "claude-haiku-4-5-20251001" => (1.0, 5.0),

        // OpenAI GPT-5.x — placeholder values; refine when GPT-5.5 pricing
        // is published. Current best public guess for the Critic provider.
        "gpt-5.5" => (5.0, 20.0),

        // Mock provider used in tests — zero cost so test assertions
        // can pin exact dollar amounts without flakiness.
        "mock" => (0.0, 0.0),

        // Fallback: assume sonnet rates. Better to slightly overestimate
        // than to record $0 for an unrecognized model in proof.json.
        _ => (3.0, 15.0),
    }
}

/// USD cost for a single (model, tokens_in, tokens_out) triple.
pub fn estimate_usd(model: &str, tokens_in: u32, tokens_out: u32) -> f64 {
    let (in_per_mtok, out_per_mtok) = price_per_mtok(model);
    (f64::from(tokens_in) * in_per_mtok + f64::from(tokens_out) * out_per_mtok) / 1_000_000.0
}

/// Aggregate USD cost across a slice of (model, tokens_in, tokens_out)
/// triples. Convenient when a runner mixes synthesis (Anthropic) +
/// critique (OpenAI fallback) + extraction (Anthropic) calls.
pub fn total_usd(calls: &[(&str, u32, u32)]) -> f64 {
    calls
        .iter()
        .map(|(m, ti, to)| estimate_usd(m, *ti, *to))
        .sum()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sonnet_pricing_is_three_and_fifteen() {
        // 1 MTok in + 1 MTok out = $3 + $15 = $18 exact.
        assert_eq!(
            estimate_usd("claude-sonnet-4-6", 1_000_000, 1_000_000),
            18.0
        );
        // Half a token's worth of each.
        assert!((estimate_usd("claude-sonnet-4-6", 500_000, 500_000) - 9.0).abs() < 1e-9);
    }

    #[test]
    fn opus_pricing_is_fifteen_and_seventyfive() {
        assert_eq!(estimate_usd("claude-opus-4-7", 1_000_000, 1_000_000), 90.0);
        assert_eq!(estimate_usd("claude-opus-4-8", 1_000_000, 1_000_000), 90.0);
    }

    #[test]
    fn haiku_pricing_is_one_and_five() {
        assert_eq!(estimate_usd("claude-haiku-4-5", 1_000_000, 1_000_000), 6.0);
    }

    #[test]
    fn mock_pricing_is_zero() {
        assert_eq!(estimate_usd("mock", 1_000_000, 1_000_000), 0.0);
        assert_eq!(estimate_usd("mock", u32::MAX, u32::MAX), 0.0);
    }

    #[test]
    fn unknown_model_falls_back_to_sonnet_rates() {
        assert_eq!(
            estimate_usd("some-future-model", 1_000_000, 1_000_000),
            estimate_usd("claude-sonnet-4-6", 1_000_000, 1_000_000),
        );
    }

    #[test]
    fn zero_tokens_is_zero_cost() {
        assert_eq!(estimate_usd("claude-sonnet-4-6", 0, 0), 0.0);
    }

    #[test]
    fn realistic_per_contract_estimate() {
        // Rough Phase 7 per-contract: ~5k extraction in/200 out × 10 calls
        // = 50k in, 2k out for extraction. Synthesis: ~10k in/2k out × 8
        // candidates = 80k in, 16k out. Critique: ~3k in/500 out × 8 ×
        // 4 axes = 96k in, 16k out. Total: ~226k in, 34k out → ~$1.19
        // for sonnet (3 × 0.226 + 15 × 0.034 = 0.678 + 0.510 = $1.188).
        let cost = estimate_usd("claude-sonnet-4-6", 226_000, 34_000);
        assert!((cost - 1.188).abs() < 0.001, "expected ~$1.19, got {cost}");
    }

    #[test]
    fn total_usd_sums_calls() {
        let cost = total_usd(&[
            ("claude-sonnet-4-6", 100_000, 50_000),
            ("gpt-5.5", 50_000, 25_000),
            ("mock", 1_000_000, 1_000_000),
        ]);
        // sonnet: 3*0.1 + 15*0.05 = 0.3 + 0.75 = 1.05
        // gpt-5.5: 5*0.05 + 20*0.025 = 0.25 + 0.5 = 0.75
        // mock: 0
        let expected = 1.05 + 0.75;
        assert!(
            (cost - expected).abs() < 1e-9,
            "got {cost}, expected {expected}"
        );
    }
}
