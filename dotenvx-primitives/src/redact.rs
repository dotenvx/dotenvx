/// Replaces literal secrets, merging overlapping (but not adjacent) matches.
/// The caller is responsible for buffering streamed text.
///
/// ```
/// use dotenvx_primitives::redact;
/// assert_eq!(redact("token=abc123", &["abc123"]), "token=[REDACTED]");
/// ```
pub fn redact(text: &str, secrets: &[&str]) -> String {
    let mut matches = Vec::new();
    for secret in secrets.iter().filter(|secret| !secret.is_empty()) {
        for (start, _) in text.char_indices() {
            if text[start..].starts_with(secret) {
                matches.push((start, start + secret.len()));
            }
        }
    }
    matches.sort_unstable();
    let mut ranges: Vec<(usize, usize)> = Vec::new();
    for (start, end) in matches {
        if let Some(previous) = ranges.last_mut() {
            if start < previous.1 {
                previous.1 = previous.1.max(end);
                continue;
            }
        }
        ranges.push((start, end));
    }
    let mut result = String::new();
    let mut cursor = 0;
    for (start, end) in ranges {
        result.push_str(&text[cursor..start]);
        result.push_str("[REDACTED]");
        cursor = end;
    }
    result.push_str(&text[cursor..]);
    result
}
