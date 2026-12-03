//! Turns monotonically growing counters (bytes, sectors) into per-second rates between two readings.

use std::time::Instant;

#[derive(Default)]
pub(crate) struct Rate {
    last: Option<(Instant, Vec<u64>)>,
}

impl Rate {
    /// Per-second rate of each counter since the previous call; zeros on the first call.
    /// A counter that went backwards (wrap, device replugged) reads as 0, never negative.
    pub fn per_sec(&mut self, now: Instant, counters: Vec<u64>) -> Vec<u64> {
        let out = match &self.last {
            Some((t, prev)) if prev.len() == counters.len() => {
                let secs = now.duration_since(*t).as_secs_f64().max(0.001);
                counters
                    .iter()
                    .zip(prev)
                    .map(|(c, p)| (c.saturating_sub(*p) as f64 / secs) as u64)
                    .collect()
            }
            _ => vec![0; counters.len()],
        };
        self.last = Some((now, counters));
        out
    }

    pub fn reset(&mut self) {
        self.last = None;
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::time::Duration;

    #[test]
    fn rates_between_readings() {
        let mut r = Rate::default();
        let t0 = Instant::now();
        assert_eq!(r.per_sec(t0, vec![100, 50]), vec![0, 0]);
        assert_eq!(
            r.per_sec(t0 + Duration::from_secs(2), vec![300, 40]),
            vec![100, 0]
        );
    }
}
