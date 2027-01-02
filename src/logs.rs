//! Bounded, thread-safe in-memory ring buffer for client-side diagnostic logs.

use std::collections::VecDeque;
use std::sync::Mutex;
use std::time::{SystemTime, UNIX_EPOCH};

use crate::protocol::LogEntry;

const SEQ_NAMESPACE_BASE: u64 = 1_000_000_000;
const MAX_MESSAGE_LEN: usize = 1024;

struct Inner {
    entries: VecDeque<LogEntry>,
    seq: u64,
}

pub struct ClientLogBuffer {
    capacity: usize,
    inner: Mutex<Inner>,
}

impl Default for ClientLogBuffer {
    fn default() -> Self {
        Self::new(300)
    }
}

impl ClientLogBuffer {
    pub fn new(capacity: usize) -> Self {
        Self {
            capacity: capacity.max(1),
            inner: Mutex::new(Inner {
                entries: VecDeque::with_capacity(capacity.max(1)),
                seq: 0,
            }),
        }
    }

    pub fn append(&self, level: &str, message: impl AsRef<str>) {
        let trimmed = message.as_ref().trim();
        if trimmed.is_empty() {
            return;
        }
        let clipped = if trimmed.chars().count() > MAX_MESSAGE_LEN {
            let mut s: String = trimmed.chars().take(MAX_MESSAGE_LEN - 3).collect();
            s.push_str("...");
            s
        } else {
            trimmed.to_string()
        };
        let norm = normalize_level(level);
        let time = utc_rfc3339_millis_now();

        if let Ok(mut guard) = self.inner.lock() {
            guard.seq += 1;
            let seq = SEQ_NAMESPACE_BASE + guard.seq;
            guard.entries.push_back(LogEntry {
                seq,
                time,
                level: norm.to_string(),
                source: "client".to_string(),
                message: clipped,
            });
            while guard.entries.len() > self.capacity {
                guard.entries.pop_front();
            }
        }
    }

    pub fn snapshot(&self) -> Vec<LogEntry> {
        self.inner
            .lock()
            .map(|g| g.entries.iter().cloned().collect())
            .unwrap_or_default()
    }

    pub fn clear(&self) {
        if let Ok(mut guard) = self.inner.lock() {
            guard.entries.clear();
        }
    }
}

fn normalize_level(raw: &str) -> &'static str {
    match raw.trim().to_ascii_lowercase().as_str() {
        "debug" => "debug",
        "warn" | "warning" => "warn",
        "error" | "err" => "error",
        _ => "info",
    }
}

pub fn utc_rfc3339_millis_now() -> String {
    let dur = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default();
    let secs = dur.as_secs() as i64;
    let millis = dur.subsec_millis();
    let days = secs.div_euclid(86_400);
    let rem = secs.rem_euclid(86_400);
    let hour = rem / 3600;
    let min = (rem % 3600) / 60;
    let sec = rem % 60;
    let (year, month, day) = civil_from_days(days);
    format!("{year:04}-{month:02}-{day:02}T{hour:02}:{min:02}:{sec:02}.{millis:03}Z")
}

/// Howard Hinnant's Euclidean affine calendar conversion (days since 1970-01-01).
pub fn civil_from_days(z: i64) -> (i64, u32, u32) {
    let z = z + 719_468;
    let era = if z >= 0 { z } else { z - 146_096 } / 146_097;
    let doe = (z - era * 146_097) as u64;
    let yoe = (doe - doe / 1460 + doe / 36524 - doe / 146_096) / 365;
    let y = yoe as i64 + era * 400;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = doy - (153 * mp + 2) / 5 + 1;
    let m = if mp < 10 { mp + 3 } else { mp - 9 };
    let year = if m <= 2 { y + 1 } else { y };
    (year, m as u32, d as u32)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn wraps_normalizes_and_clears() {
        let buf = ClientLogBuffer::new(3);
        buf.append("info", "one");
        buf.append("warning", "two");
        buf.append("err", "three");
        buf.append("debug", "four");
        buf.append("info", "   ");

        let snap = buf.snapshot();
        assert_eq!(snap.len(), 3);
        assert_eq!(
            snap.iter().map(|e| e.message.as_str()).collect::<Vec<_>>(),
            vec!["two", "three", "four"]
        );
        assert_eq!(
            snap.iter().map(|e| e.level.as_str()).collect::<Vec<_>>(),
            vec!["warn", "error", "debug"]
        );
        assert!(snap.iter().all(|e| e.source == "client"));
        assert!(snap.iter().all(|e| e.time.ends_with('Z')));

        buf.clear();
        assert!(buf.snapshot().is_empty());
    }

    #[test]
    fn epoch_date_conversion_is_accurate() {
        assert_eq!(civil_from_days(0), (1970, 1, 1));
        assert_eq!(civil_from_days(20_820), (2027, 1, 2));
    }
}
