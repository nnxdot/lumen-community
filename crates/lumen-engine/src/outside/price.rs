//! r29-spending (132): a short list of the common models' list prices, in dollars per million tokens (input, output,
//! cache read, cache write), for the agents' own use whose history wrote no money. What it works out is what that use
//! would cost at these prices: an estimate, never what was paid (a subscription pays by the month). A model not on the
//! list is counted in tokens only. From the providers' published API prices (Anthropic, OpenAI, Google); OpenAI and
//! Google charge nothing apart for writing their cache.

/// The prices of a model as its history names it (`claude-sonnet-4-5-20250929`, `anthropic/claude-opus-4-1`,
/// `gpt-5-codex`), or `None` when it is not on the list.
pub fn of(model: &str) -> Option<[f64; 4]> {
    let m = model.to_ascii_lowercase();
    let m = m.rsplit('/').next().unwrap_or(&m);
    // Standard list rates, short context and the default write duration.
    // https://platform.claude.com/docs/en/about-claude/pricing
    // https://developers.openai.com/api/docs/pricing
    // https://models.dev/api.json (OpenCode Go)
    // Match exact ids (including dated variants), never a free or unknown tier.
    let key = super::model_key(m);
    match key.as_str() {
        "claude-opus-5-5" | "claude-opus-5.5" => return Some([4.0, 20.0, 0.2, 5.0]),
        "claude-sonnet-5-5" | "claude-sonnet-5.5" => return Some([2.0, 10.0, 0.1, 2.5]),
        "claude-haiku-5-5" | "claude-haiku-5.5" => return Some([0.1, 0.5, 0.01, 0.125]),
        "claude-fable-5-2" | "claude-fable-5.2" | "claude-mythos-5-2" => return Some([8.0, 40.0, 0.2, 10.0]),
        "gpt-6.3-astra" => return Some([8.0, 40.0, 0.4, 10.0]),
        "gpt-6.2-sol" => return Some([2.0, 10.0, 0.1, 2.5]),
        "gpt-6.1-terra" => return Some([1.0, 5.0, 0.05, 1.25]),
        "gpt-6-luna" => return Some([0.1, 0.5, 0.01, 0.125]),
        "deepseek-v4.1-flash" => return Some([0.15, 0.6, 0.003, 0.0]),
        "glm-5.3-flash" => return Some([0.15, 0.5, 0.03, 0.0]),
        "minimax-m3.1-flash" => return Some([0.15, 0.6, 0.015, 0.0]),
        "kimi-k3.1-pro" => return Some([2.0, 10.0, 0.2, 2.0]),
        _ => {}
    }
    let has = |xs: &[&str]| xs.iter().any(|x| m.contains(x));
    // Anthropic: the newer Opus first (its price fell with 4.5), then the older.
    if has(&["opus-4-5", "opus-4.5", "opus-4-6", "opus-4.6"]) {
        return Some([5.0, 25.0, 0.5, 6.25]);
    }
    if has(&["opus-4", "claude-3-opus", "opus-3"]) {
        return Some([15.0, 75.0, 1.5, 18.75]);
    }
    if has(&["sonnet-4", "sonnet-3-7", "sonnet-3.7", "3-7-sonnet", "3-5-sonnet", "sonnet-3-5", "sonnet-3.5"]) {
        return Some([3.0, 15.0, 0.3, 3.75]);
    }
    if has(&["haiku-4-5", "haiku-4.5"]) {
        return Some([1.0, 5.0, 0.1, 1.25]);
    }
    if has(&["3-5-haiku", "haiku-3-5", "haiku-3.5"]) {
        return Some([0.8, 4.0, 0.08, 1.0]);
    }
    // OpenAI: the smaller and the newer before plain gpt-5.
    if m.starts_with("gpt-5.2") {
        return Some([1.75, 14.0, 0.175, 0.0]);
    }
    if (m.starts_with("gpt-5") && m.contains("mini")) || m == "codex-mini-latest" {
        return Some([0.25, 2.0, 0.025, 0.0]);
    }
    if m.starts_with("gpt-5") && m.contains("nano") {
        return Some([0.05, 0.4, 0.005, 0.0]);
    }
    if m.starts_with("gpt-5") {
        return Some([1.25, 10.0, 0.125, 0.0]);
    }
    if m.starts_with("gpt-4.1-mini") {
        return Some([0.4, 1.6, 0.1, 0.0]);
    }
    if m.starts_with("gpt-4.1") {
        return Some([2.0, 8.0, 0.5, 0.0]);
    }
    if m.starts_with("o4-mini") {
        return Some([1.1, 4.4, 0.275, 0.0]);
    }
    if m.starts_with("o3") && !m.starts_with("o3-mini") {
        return Some([2.0, 8.0, 0.5, 0.0]);
    }
    // Google.
    if m.starts_with("gemini-2.5-pro") {
        return Some([1.25, 10.0, 0.31, 0.0]);
    }
    if m.starts_with("gemini-2.5-flash") {
        return Some([0.3, 2.5, 0.075, 0.0]);
    }
    None
}

/// What tokens of a model would cost at its list prices.
pub fn worked(model: &str, i: u64, o: u64, cr: u64, cw: u64) -> Option<f64> {
    let p = of(model)?;
    Some((i as f64 * p[0] + o as f64 * p[1] + cr as f64 * p[2] + cw as f64 * p[3]) / 1e6)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_list_knows_the_common_models_and_no_others() {
        assert_eq!(of("claude-sonnet-4-5-20250929"), Some([3.0, 15.0, 0.3, 3.75]));
        assert_eq!(of("anthropic/claude-opus-4-1"), Some([15.0, 75.0, 1.5, 18.75]));
        assert_eq!(of("claude-opus-4-5-20251101"), Some([5.0, 25.0, 0.5, 6.25]));
        assert_eq!(of("claude-haiku-4-5"), Some([1.0, 5.0, 0.1, 1.25]));
        assert_eq!(of("gpt-5-codex"), Some([1.25, 10.0, 0.125, 0.0]));
        assert_eq!(of("gpt-5.1-codex-mini"), Some([0.25, 2.0, 0.025, 0.0]));
        assert_eq!(of("gpt-5.2"), Some([1.75, 14.0, 0.175, 0.0]));
        assert_eq!(of("o3-mini"), None);
        assert_eq!(of("anthropic/claude-opus-5-5-20261101"), Some([4.0, 20.0, 0.2, 5.0]));
        assert_eq!(of("gpt-6.3-astra"), Some([8.0, 40.0, 0.4, 10.0]));
        assert_eq!(of("deepseek-v4.1-flash-free"), None);
        assert_eq!(of("claude-opus-unknown"), None, "a model the list does not have is not guessed");
        assert_eq!(of(""), None);
        let w = worked("claude-sonnet-4-5", 1_000_000, 100_000, 2_000_000, 0).unwrap();
        assert!((w - (3.0 + 1.5 + 0.6)).abs() < 1e-9);
    }
}
