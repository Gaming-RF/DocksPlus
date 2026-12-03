//! Calendar maths without a date library: local date/time from ms + UTC offset, month lengths, moon phase, sunrise/sunset.

/// A local moment broken down.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Local {
    pub year: i64,
    pub month: u32,   // 1-12
    pub day: u32,     // 1-31
    pub weekday: u32, // 0 = Monday … 6 = Sunday
    pub hour: u32,
    pub minute: u32,
    pub second: u32,
    /// Days since 1970-01-01 (local).
    pub days: i64,
    /// Seconds since local midnight.
    pub secs: i64,
}

pub const MONTHS: [&str; 12] = [
    "January",
    "February",
    "March",
    "April",
    "May",
    "June",
    "July",
    "August",
    "September",
    "October",
    "November",
    "December",
];
pub const WEEKDAYS: [&str; 7] = [
    "Monday",
    "Tuesday",
    "Wednesday",
    "Thursday",
    "Friday",
    "Saturday",
    "Sunday",
];

/// (year, month, day) from days since 1970-01-01 (Howard Hinnant's civil_from_days).
pub fn civil(days: i64) -> (i64, u32, u32) {
    let z = days + 719_468;
    let era = z.div_euclid(146_097);
    let doe = z.rem_euclid(146_097);
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = (doy - (153 * mp + 2) / 5 + 1) as u32;
    let m = if mp < 10 { mp + 3 } else { mp - 9 } as u32;
    (yoe + era * 400 + i64::from(m <= 2), m, d)
}

/// Days since 1970-01-01 of a date (days_from_civil).
pub fn days_from(y: i64, m: u32, d: u32) -> i64 {
    let y = if m <= 2 { y - 1 } else { y };
    let era = y.div_euclid(400);
    let yoe = y.rem_euclid(400);
    let mp = if m > 2 { m - 3 } else { m + 9 } as i64;
    let doy = (153 * mp + 2) / 5 + d as i64 - 1;
    let doe = yoe * 365 + yoe / 4 - yoe / 100 + doy;
    era * 146_097 + doe - 719_468
}

pub fn local(now_ms: i64, offset_min: i64) -> Local {
    let t = now_ms.div_euclid(1000) + offset_min * 60;
    let days = t.div_euclid(86_400);
    let secs = t.rem_euclid(86_400);
    let (year, month, day) = civil(days);
    Local {
        year,
        month,
        day,
        weekday: (days + 3).rem_euclid(7) as u32, // 1970-01-01 was a Thursday
        hour: (secs / 3600) as u32,
        minute: (secs / 60 % 60) as u32,
        second: (secs % 60) as u32,
        days,
        secs,
    }
}

pub fn leap(y: i64) -> bool {
    (y % 4 == 0 && y % 100 != 0) || y % 400 == 0
}

pub fn month_len(y: i64, m: u32) -> u32 {
    match m {
        2 if leap(y) => 29,
        2 => 28,
        4 | 6 | 9 | 11 => 30,
        _ => 31,
    }
}

pub fn year_len(y: i64) -> u32 {
    if leap(y) {
        366
    } else {
        365
    }
}

/// "YYYY-MM-DD" -> days since 1970.
pub fn parse_date(s: &str) -> Option<i64> {
    let mut p = s.trim().splitn(3, '-');
    let y = p.next()?.parse().ok()?;
    let m: u32 = p.next()?.parse().ok()?;
    let d: u32 = p.next()?.parse().ok()?;
    ((1..=12).contains(&m) && d >= 1 && d <= month_len(y, m)).then(|| days_from(y, m, d))
}

/// Moon age as a fraction of the synodic month (0 = new, 0.5 = full).
pub fn moon_phase(now_ms: i64) -> f64 {
    const SYNODIC: f64 = 29.530_588_853;
    const NEW_2000_MS: f64 = 947_182_440_000.0; // 2000-01-06 18:14 UTC
    ((now_ms as f64 - NEW_2000_MS) / 86_400_000.0 / SYNODIC).rem_euclid(1.0)
}

pub fn moon_name(phase: f64) -> &'static str {
    const NAMES: [&str; 8] = [
        "New Moon",
        "Waxing Crescent",
        "First Quarter",
        "Waxing Gibbous",
        "Full Moon",
        "Waning Gibbous",
        "Last Quarter",
        "Waning Crescent",
    ];
    NAMES[((phase * 8.0 + 0.5).floor() as usize) % 8]
}

/// Lit fraction of the disc for a phase.
pub fn moon_lit(phase: f64) -> f64 {
    (1.0 - (phase * std::f64::consts::TAU).cos()) / 2.0
}

/// Sunrise and sunset in minutes after local midnight (NOAA approximation); None in polar day / night.
pub fn sun_times(days: i64, lat: f64, lon: f64, offset_min: i64) -> Option<(f64, f64)> {
    let (y, _, _) = civil(days);
    let doy = (days - days_from(y, 1, 1) + 1) as f64;
    let g = std::f64::consts::TAU / year_len(y) as f64 * (doy - 1.0);
    let eqtime = 229.18
        * (0.000075 + 0.001868 * g.cos()
            - 0.032077 * g.sin()
            - 0.014615 * (2.0 * g).cos()
            - 0.040849 * (2.0 * g).sin());
    let decl = 0.006918 - 0.399912 * g.cos() + 0.070257 * g.sin() - 0.006758 * (2.0 * g).cos()
        + 0.000907 * (2.0 * g).sin()
        - 0.002697 * (3.0 * g).cos()
        + 0.00148 * (3.0 * g).sin();
    let lat_r = lat.to_radians();
    let cos_ha =
        (90.833f64.to_radians().cos() / (lat_r.cos() * decl.cos())) - lat_r.tan() * decl.tan();
    if !(-1.0..=1.0).contains(&cos_ha) {
        return None;
    }
    let ha = cos_ha.acos().to_degrees();
    let noon = 720.0 - 4.0 * lon - eqtime + offset_min as f64;
    Some((noon - 4.0 * ha, noon + 4.0 * ha))
}

pub fn hm(minutes: f64) -> String {
    let m = minutes.rem_euclid(1440.0).round() as i64;
    format!("{:02}:{:02}", m / 60 % 24, m % 60)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn dates_round_trip_and_known_days() {
        for d in [-1000, 0, 11_016, 20_000, 20_789, 30_000] {
            let (y, m, dd) = civil(d);
            assert_eq!(days_from(y, m, dd), d);
        }
        // 2026-12-02 12:30 UTC is a Wednesday.
        let l = local(1_796_214_600_000, 0);
        assert_eq!(
            (l.year, l.month, l.day, l.weekday, l.hour, l.minute),
            (2026, 12, 2, 2, 12, 30)
        );
        // +14:00 crosses into Thursday.
        assert_eq!(local(1_796_214_600_000, 14 * 60).weekday, 3);
        assert_eq!(parse_date("2024-02-29"), Some(days_from(2024, 2, 29)));
        assert_eq!(parse_date("2023-02-29"), None);
        assert_eq!(month_len(2024, 2), 29);
    }

    #[test]
    fn moon_and_sun() {
        // 2024-04-08 (eclipse) was a new moon; 2024-04-23 23:49 UTC a full moon.
        let new = days_from(2024, 4, 8) * 86_400_000 + 18 * 3_600_000;
        assert!(moon_phase(new) < 0.03 || moon_phase(new) > 0.97);
        let full = days_from(2024, 4, 23) * 86_400_000 + 23 * 3_600_000;
        assert_eq!(moon_name(moon_phase(full)), "Full Moon");
        // London on the June solstice: about 04:43 / 21:21 BST.
        let (rise, set) = sun_times(days_from(2025, 6, 21), 51.5, -0.13, 60).unwrap();
        assert!(
            (rise - 283.0).abs() < 5.0 && (set - 1281.0).abs() < 5.0,
            "{rise} {set}"
        );
        assert!(
            sun_times(days_from(2025, 6, 21), 80.0, 0.0, 0).is_none(),
            "midnight sun"
        );
    }
}
