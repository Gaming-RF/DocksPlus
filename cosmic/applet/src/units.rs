//! Number formatting for panel figures and popups: bytes, rates, percentages (fixed width where it is drawn in the bar).

const UNITS: [&str; 5] = ["B", "KB", "MB", "GB", "TB"];

fn scale(b: u64) -> (f64, usize) {
    let mut v = b as f64;
    let mut i = 0;
    while v >= 1024.0 && i < UNITS.len() - 1 {
        v /= 1024.0;
        i += 1;
    }
    (v, i)
}

/// "512 MB", "1.4 GB" (one decimal below 10).
pub fn bytes(b: u64) -> String {
    let (v, i) = scale(b);
    if i == 0 || v >= 10.0 {
        format!("{v:.0} {}", UNITS[i])
    } else {
        format!("{v:.1} {}", UNITS[i])
    }
}

/// "1.2 MB/s".
pub fn rate(bps: u64) -> String {
    format!("{}/s", bytes(bps))
}

/// Compact panel form, always 4 chars: "1.4T", " 12M", "999K", "  0B".
pub fn short(b: u64) -> String {
    let (v, i) = scale(b);
    let unit = &UNITS[i][..1];
    if i > 0 && v < 10.0 {
        format!("{v:.1}{unit}")
    } else {
        format!("{:>3}{unit}", v.round() as u64)
    }
}

/// " 7%", "42%", "100%" -> always at least 3 chars so the panel does not jitter.
pub fn pct(p: f64) -> String {
    format!("{:>2}%", p.round().clamp(0.0, 100.0) as u64)
}

pub fn share(part: u64, total: u64) -> f64 {
    if total == 0 {
        0.0
    } else {
        part as f64 * 100.0 / total as f64
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn formats() {
        assert_eq!(bytes(512), "512 B");
        assert_eq!(bytes(1536 * 1024), "1.5 MB");
        assert_eq!(bytes(40 * 1024 * 1024 * 1024), "40 GB");
        assert_eq!(rate(2048), "2.0 KB/s");
        assert_eq!(short(1_500_000_000_000), "1.4T");
        assert_eq!(short(12 * 1024 * 1024), " 12M");
        assert_eq!(short(0), "  0B");
        assert_eq!(pct(7.4), " 7%");
        assert_eq!(pct(100.0), "100%");
        assert_eq!(share(1, 4), 25.0);
    }
}
