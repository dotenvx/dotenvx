/// Incremental masking for one byte stream.
#[derive(Default)]
pub struct OutputRedactor {
    secrets: Vec<String>,
    buffer: Vec<u8>,
    base: usize,
    emitted: usize,
    masked_end: Option<usize>,
}

impl OutputRedactor {
    pub fn add(&mut self, secrets: &[String]) {
        for secret in secrets {
            if !secret.is_empty() && !self.secrets.contains(secret) {
                self.secrets.push(secret.clone());
            }
        }
    }

    pub fn write(&mut self, chunk: &[u8]) -> Vec<u8> {
        self.render(chunk, false)
    }

    pub fn finish(&mut self) -> Vec<u8> {
        let output = self.render(&[], true);
        self.buffer.clear();
        self.base = 0;
        self.emitted = 0;
        self.masked_end = None;
        output
    }

    fn render(&mut self, chunk: &[u8], finished: bool) -> Vec<u8> {
        let Self {
            secrets,
            buffer,
            base,
            emitted,
            masked_end,
        } = self;
        let secrets: Vec<_> = secrets.iter().map(|secret| secret.as_bytes()).collect();
        let history = secrets.iter().map(|secret| secret.len()).max().unwrap_or(1) - 1;
        buffer.extend_from_slice(chunk);
        let mut safe = buffer.len();
        if !finished {
            for secret in &secrets {
                for len in 1..secret.len().min(buffer.len() + 1) {
                    if buffer.ends_with(&secret[..len]) {
                        safe = safe.min(buffer.len() - len);
                    }
                }
            }
        }
        let mut ranges: Vec<(usize, usize)> = Vec::new();
        for secret in &secrets {
            for (start, window) in buffer.windows(secret.len()).enumerate() {
                if window == *secret {
                    ranges.push((*base + start, *base + start + secret.len()));
                }
            }
        }
        ranges.sort_unstable();
        let mut merged: Vec<(usize, usize)> = Vec::new();
        for (start, end) in ranges {
            if let Some(previous) = merged.last_mut() {
                if start < previous.1 {
                    previous.1 = previous.1.max(end);
                    continue;
                }
            }
            merged.push((start, end));
        }
        let limit = *base + safe;
        let mut rendered = Vec::new();
        for (start, end) in merged {
            if end <= *emitted || start >= limit {
                continue;
            }
            if start > *emitted {
                rendered.extend_from_slice(&buffer[*emitted - *base..start - *base]);
            }
            if masked_end.is_none_or(|previous| start >= previous) {
                rendered.extend_from_slice(b"[REDACTED]");
            }
            *masked_end = Some(masked_end.unwrap_or(0).max(end));
            *emitted = end.min(limit);
        }
        if *emitted < limit {
            rendered.extend_from_slice(&buffer[*emitted - *base..safe]);
            *emitted = limit;
        }
        let discard = safe.saturating_sub(history);
        buffer.drain(..discard);
        *base += discard;
        rendered
    }
}

#[cfg(test)]
mod tests {
    use super::OutputRedactor;

    #[test]
    fn masks_overlapping_values_across_writes() {
        let mut redactor = OutputRedactor::default();
        redactor.add(&["abc".into(), "bcd".into()]);
        let mut output = redactor.write(b"\xffab");
        output.extend(redactor.write(b"c"));
        output.extend(redactor.write(b"d\n"));
        output.extend(redactor.finish());
        assert_eq!(output, b"\xff[REDACTED]\n");
    }
}
