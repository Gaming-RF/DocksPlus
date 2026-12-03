//! Secrets: spots one-time codes, card numbers, private keys and API tokens so they are masked and forgotten.

use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Secret {
    Otp,
    Card,
    Key,
    Token,
}

impl Secret {
    pub fn as_str(self) -> &'static str {
        match self {
            Secret::Otp => "otp",
            Secret::Card => "card",
            Secret::Key => "key",
            Secret::Token => "token",
        }
    }

    pub fn parse(s: &str) -> Option<Secret> {
        Some(match s {
            "otp" => Secret::Otp,
            "card" => Secret::Card,
            "key" => Secret::Key,
            "token" => Secret::Token,
            _ => return None,
        })
    }
}

const TOKEN_PREFIXES: &[&str] = &[
    "ghp_",
    "gho_",
    "ghu_",
    "ghs_",
    "ghr_",
    "github_pat_",
    "glpat-",
    "sk-",
    "sk_live_",
    "sk_test_",
    "rk_live_",
    "pk_live_",
    "xoxb-",
    "xoxp-",
    "xoxa-",
    "npm_",
    "hf_",
    "AKIA",
    "ASIA",
    "AIza",
    "ya29.",
];

pub fn detect(text: &str) -> Option<Secret> {
    let t = text.trim();
    if t.contains("-----BEGIN") && t.contains("PRIVATE KEY") {
        return Some(Secret::Key);
    }
    if t.contains(char::is_whitespace) && !is_grouped_digits(t) {
        return None; // secrets below are single tokens
    }
    let digits: String = t.chars().filter(|c| c.is_ascii_digit()).collect();
    if is_grouped_digits(t) {
        if (6..=8).contains(&digits.len()) {
            return Some(Secret::Otp);
        }
        if (13..=19).contains(&digits.len()) && luhn(&digits) {
            return Some(Secret::Card);
        }
        return None;
    }
    if TOKEN_PREFIXES
        .iter()
        .any(|p| t.starts_with(p) && t.len() >= p.len() + 16)
        || is_jwt(t)
    {
        return Some(Secret::Token);
    }
    (t.len() >= 32 && high_entropy(t)).then_some(Secret::Token)
}

/// Digits, optionally grouped by single spaces or dashes ("123 456", "4111-1111-1111-1111").
fn is_grouped_digits(t: &str) -> bool {
    !t.is_empty()
        && t.starts_with(|c: char| c.is_ascii_digit())
        && t.ends_with(|c: char| c.is_ascii_digit())
        && t.chars()
            .all(|c| c.is_ascii_digit() || c == ' ' || c == '-')
        && !t.contains("  ")
        && !t.contains("--")
}

fn luhn(digits: &str) -> bool {
    let sum: u32 = digits
        .bytes()
        .rev()
        .enumerate()
        .map(|(i, b)| {
            let d = (b - b'0') as u32;
            if i % 2 == 1 {
                let x = d * 2;
                if x > 9 {
                    x - 9
                } else {
                    x
                }
            } else {
                d
            }
        })
        .sum();
    sum.is_multiple_of(10)
}

fn is_jwt(t: &str) -> bool {
    let parts: Vec<&str> = t.split('.').collect();
    parts.len() == 3
        && parts[0].starts_with("eyJ")
        && parts[1].starts_with("eyJ")
        && parts[2].len() >= 16
}

/// Mixed-case + digits and > 4.2 bits/char: random keys, not words, hashes (hex tops out at 4) or paths.
fn high_entropy(t: &str) -> bool {
    if !t
        .chars()
        .all(|c| c.is_ascii_alphanumeric() || "-_+/=".contains(c))
    {
        return false;
    }
    let has = |f: fn(&char) -> bool| t.chars().any(|c| f(&c));
    if !(has(char::is_ascii_lowercase)
        && has(char::is_ascii_uppercase)
        && has(char::is_ascii_digit))
    {
        return false;
    }
    let mut counts = [0u32; 128];
    for b in t.bytes() {
        counts[b as usize] += 1;
    }
    let n = t.len() as f64;
    let bits: f64 = counts
        .iter()
        .filter(|c| **c > 0)
        .map(|c| {
            let p = *c as f64 / n;
            -p * p.log2()
        })
        .sum();
    bits > 4.2
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn spots_secrets() {
        assert_eq!(detect("482913"), Some(Secret::Otp));
        assert_eq!(detect(" 482 913 "), Some(Secret::Otp));
        assert_eq!(detect("4111 1111 1111 1111"), Some(Secret::Card));
        assert_eq!(
            detect("ghp_abcdefghijklmnopqrstuvwxyz0123456789"),
            Some(Secret::Token)
        );
        assert_eq!(detect("AKIAIOSFODNN7EXAMPLE"), Some(Secret::Token));
        assert_eq!(
            detect("-----BEGIN OPENSSH PRIVATE KEY-----\nabc\n-----END OPENSSH PRIVATE KEY-----"),
            Some(Secret::Key)
        );
        assert_eq!(detect("eyJhbGciOiJIUzI1NiJ9.eyJzdWIiOiIxMjM0In0.dozjgNryP4J3jVmNHl0w5N_XgL0n3I9PlFUP0THsR8U"), Some(Secret::Token));
        assert_eq!(
            detect("q7Zt3RmV9xKp2LwN8bYc4HdJ6fGs1TaE"),
            Some(Secret::Token)
        );
    }

    #[test]
    fn leaves_ordinary_text() {
        assert_eq!(detect("2024"), None);
        assert_eq!(detect("4111 1111 1111 1112"), None); // fails Luhn
        assert_eq!(detect("Meet at 10 tomorrow"), None);
        assert_eq!(detect("da39a3ee5e6b4b0d3255bfef95601890afd80709"), None); // sha1: hex
        assert_eq!(detect("/home/user/Documents/Projects/DocksPlus/core"), None);
        assert_eq!(detect("sk-"), None);
    }
}
