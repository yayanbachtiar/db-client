//! Pure, zero-dependency client-side PII data masking for screen sharing and safe exports.
//!
//! Masking operates strictly at display/export time — underlying `live_rows`, `QueryResult`,
//! and staged edits remain untouched so database mutations stay truthful.

use serde::{Deserialize, Serialize};

/// Strategy used to obscure a sensitive cell value when Privacy Mode is active.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum MaskStrategy {
    /// Preserves minimal non-sensitive context (e.g., `a***@example.com`, `+62••••••89`).
    #[default]
    Partial,
    /// Replaces the entire value with fixed bullet characters.
    Redact,
    /// Deterministic short FNV-1a hex digest (`#a3f91c`) so matching values stay correlatable.
    HashPreview,
    /// Displays `NULL` regardless of underlying content.
    Null,
}

impl MaskStrategy {
    pub const ALL: [Self; 4] = [Self::Partial, Self::Redact, Self::HashPreview, Self::Null];

    pub fn label(self) -> &'static str {
        match self {
            Self::Partial => "Partial",
            Self::Redact => "Redact",
            Self::HashPreview => "Hash",
            Self::Null => "NULL",
        }
    }
}

/// A column-name pattern rule that triggers masking when Privacy Mode is active.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct MaskRule {
    pub pattern: String,
    #[serde(default)]
    pub strategy: MaskStrategy,
    #[serde(default = "default_true")]
    pub enabled: bool,
}

fn default_true() -> bool {
    true
}

/// Sensible built-in masking rules covering common PII and secret column names.
pub fn default_mask_rules() -> Vec<MaskRule> {
    let presets: &[(&str, MaskStrategy)] = &[
        ("*email*", MaskStrategy::Partial),
        ("*phone*", MaskStrategy::Partial),
        ("*mobile*", MaskStrategy::Partial),
        ("*token*", MaskStrategy::Redact),
        ("*secret*", MaskStrategy::Redact),
        ("*password*", MaskStrategy::Redact),
        ("*api_key*", MaskStrategy::Redact),
        ("*ssn*", MaskStrategy::Redact),
        ("*nik*", MaskStrategy::Partial),
        ("*npwp*", MaskStrategy::Partial),
        ("*card*", MaskStrategy::Partial),
        ("*iban*", MaskStrategy::Partial),
    ];
    presets
        .iter()
        .map(|(pat, strategy)| MaskRule {
            pattern: (*pat).to_string(),
            strategy: *strategy,
            enabled: true,
        })
        .collect()
}

/// Case-insensitive wildcard matcher supporting `*` (matches zero or more characters).
pub fn glob_match(pattern: &str, text: &str) -> bool {
    let p: Vec<char> = pattern
        .trim()
        .chars()
        .map(|c| c.to_ascii_lowercase())
        .collect();
    if p.is_empty() {
        return false;
    }
    let s: Vec<char> = text.chars().map(|c| c.to_ascii_lowercase()).collect();

    let (mut pi, mut si) = (0usize, 0usize);
    let mut star_idx: Option<usize> = None;
    let mut match_idx = 0usize;

    while si < s.len() {
        if pi < p.len() && p[pi] == s[si] {
            pi += 1;
            si += 1;
        } else if pi < p.len() && p[pi] == '*' {
            star_idx = Some(pi);
            match_idx = si;
            pi += 1;
        } else if let Some(star) = star_idx {
            pi = star + 1;
            match_idx += 1;
            si = match_idx;
        } else {
            return false;
        }
    }

    while pi < p.len() && p[pi] == '*' {
        pi += 1;
    }

    pi == p.len()
}

/// Returns the first enabled rule matching `column_name`, if any.
pub fn match_column_rule<'a>(column_name: &str, rules: &'a [MaskRule]) -> Option<&'a MaskRule> {
    rules
        .iter()
        .find(|r| r.enabled && glob_match(&r.pattern, column_name))
}

/// Deterministic 64-bit FNV-1a hash formatted as a compact 6-hex-char tag (e.g., `#a3f91c`).
fn fnv1a_short_hash(raw: &str) -> String {
    let mut hash: u64 = 0xcbf29ce484222325;
    for b in raw.as_bytes() {
        hash ^= u64::from(*b);
        hash = hash.wrapping_mul(0x100000001b3);
    }
    format!("#{:06x}", hash & 0x00ff_ffff)
}

fn partial_mask(raw: &str) -> String {
    let chars: Vec<char> = raw.chars().collect();
    let len = chars.len();
    if len == 0 {
        return String::new();
    }
    if len <= 2 {
        return "•••".to_string();
    }

    // Email pattern: preserve first char of local part and domain.
    if let Some(at_pos) = chars.iter().position(|&c| c == '@')
        && at_pos > 0
        && at_pos + 1 < len
    {
        let first = chars[0];
        let domain: String = chars[at_pos..].iter().collect();
        return format!("{first}***{domain}");
    }

    // Phone / numeric identifier: keep prefix (up to 3 chars) and last 2 chars.
    let is_phone_like = chars
        .iter()
        .all(|c| c.is_ascii_digit() || matches!(c, '+' | '-' | ' ' | '(' | ')'));
    if is_phone_like && len >= 7 {
        let prefix_len = if chars[0] == '+' { 3 } else { 2 };
        let prefix: String = chars[..prefix_len].iter().collect();
        let suffix: String = chars[len - 2..].iter().collect();
        return format!("{prefix}••••••{suffix}");
    }

    // Generic UTF-8-safe partial mask.
    if len <= 5 {
        return format!("{}•••{}", chars[0], chars[len - 1]);
    }
    let head: String = chars[..2].iter().collect();
    let tail: String = chars[len - 2..].iter().collect();
    format!("{head}••••{tail}")
}

/// Applies `strategy` to a cell display string. Preserves exact `"NULL"` so nullness stays visible.
pub fn mask_value(raw: &str, strategy: MaskStrategy) -> String {
    if raw == "NULL" {
        return "NULL".to_string();
    }
    match strategy {
        MaskStrategy::Partial => partial_mask(raw),
        MaskStrategy::Redact => "••••••".to_string(),
        MaskStrategy::HashPreview => fnv1a_short_hash(raw),
        MaskStrategy::Null => "NULL".to_string(),
    }
}

/// Convenience helper returning a masked value if any enabled rule matches `column_name`.
pub fn mask_if_matched(column_name: &str, raw: &str, rules: &[MaskRule]) -> Option<String> {
    match_column_rule(column_name, rules).map(|rule| mask_value(raw, rule.strategy))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn glob_match_is_case_insensitive_and_supports_wildcards() {
        assert!(glob_match("*email*", "user_email"));
        assert!(glob_match("*email*", "EMAIL"));
        assert!(glob_match("*email*", "contactEmailAddress"));
        assert!(glob_match("api_*_key", "api_live_key"));
        assert!(!glob_match("*email*", "username"));
        assert!(!glob_match("", "email"));
        assert!(glob_match("id", "ID"));
        assert!(!glob_match("id", "user_id"));
    }

    #[test]
    fn partial_mask_handles_email_phone_utf8_and_short() {
        assert_eq!(
            mask_value("alice@example.com", MaskStrategy::Partial),
            "a***@example.com"
        );
        assert_eq!(
            mask_value("+628123456789", MaskStrategy::Partial),
            "+62••••••89"
        );
        assert_eq!(mask_value("0812345678", MaskStrategy::Partial), "08••••••78");
        assert_eq!(mask_value("secret_token", MaskStrategy::Partial), "se••••en");
        assert_eq!(mask_value("ab", MaskStrategy::Partial), "•••");
        assert_eq!(mask_value("a", MaskStrategy::Partial), "•••");
        // Multi-byte UTF-8 safety (must never panic on byte slices).
        assert_eq!(mask_value("日本語テスト", MaskStrategy::Partial), "日本••••スト");
        assert_eq!(mask_value("🚀🔥💎🎯", MaskStrategy::Partial), "🚀•••🎯");
    }

    #[test]
    fn preserves_null_literal_across_strategies() {
        for strategy in MaskStrategy::ALL {
            assert_eq!(mask_value("NULL", strategy), "NULL");
        }
    }

    #[test]
    fn hash_preview_is_deterministic_and_compact() {
        let h1 = mask_value("alice@example.com", MaskStrategy::HashPreview);
        let h2 = mask_value("alice@example.com", MaskStrategy::HashPreview);
        let h3 = mask_value("bob@example.com", MaskStrategy::HashPreview);
        assert_eq!(h1, h2);
        assert_ne!(h1, h3);
        assert!(h1.starts_with('#'));
        assert_eq!(h1.len(), 7);
    }

    #[test]
    fn redact_and_null_strategies_work() {
        assert_eq!(mask_value("super-secret", MaskStrategy::Redact), "••••••");
        assert_eq!(mask_value("super-secret", MaskStrategy::Null), "NULL");
    }

    #[test]
    fn rule_precedence_and_disabled_rules() {
        let rules = vec![
            MaskRule {
                pattern: "*email*".into(),
                strategy: MaskStrategy::Redact,
                enabled: false,
            },
            MaskRule {
                pattern: "*email*".into(),
                strategy: MaskStrategy::HashPreview,
                enabled: true,
            },
            MaskRule {
                pattern: "*user_email*".into(),
                strategy: MaskStrategy::Partial,
                enabled: true,
            },
        ];
        // First *enabled* matching rule wins.
        let matched = match_column_rule("user_email", &rules).expect("should match");
        assert_eq!(matched.strategy, MaskStrategy::HashPreview);
        assert!(match_column_rule("order_total", &rules).is_none());
    }

    #[test]
    fn default_rules_cover_common_pii_and_secrets() {
        let rules = default_mask_rules();
        for col in [
            "email",
            "user_email",
            "phone_number",
            "mobile",
            "access_token",
            "client_secret",
            "password_hash",
            "api_key",
            "ssn",
            "nik",
            "npwp",
            "card_number",
            "iban",
        ] {
            assert!(
                match_column_rule(col, &rules).is_some(),
                "expected default rule to match column '{col}'"
            );
        }
        assert!(match_column_rule("created_at", &rules).is_none());
        assert!(match_column_rule("total_amount", &rules).is_none());
    }
}
