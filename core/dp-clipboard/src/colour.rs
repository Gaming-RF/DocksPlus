//! Colour: parse HEX / rgb() / hsl() / oklch() text and write it back in any of those notations.

/// sRGB, each channel 0–1, plus alpha 0–1.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Rgba {
    pub r: f64,
    pub g: f64,
    pub b: f64,
    pub a: f64,
}

pub fn parse(s: &str) -> Option<Rgba> {
    let t = s.trim().to_ascii_lowercase();
    if let Some(h) = t.strip_prefix('#') {
        return hex(h);
    }
    let (name, args) = t.strip_suffix(')')?.split_once('(')?;
    let parts: Vec<&str> = args
        .split(|c: char| c == ',' || c == '/' || c.is_whitespace())
        .filter(|p| !p.is_empty())
        .collect();
    if !(3..=4).contains(&parts.len()) {
        return None;
    }
    let alpha = match parts.get(3) {
        Some(a) => num(a, 1.0)?,
        None => 1.0,
    };
    let c = match name {
        "rgb" | "rgba" => Rgba {
            r: num(parts[0], 255.0)?,
            g: num(parts[1], 255.0)?,
            b: num(parts[2], 255.0)?,
            a: alpha,
        },
        "hsl" | "hsla" => {
            let h = parts[0].trim_end_matches("deg").parse::<f64>().ok()?;
            let (r, g, b) = hsl_to_rgb(h, num(parts[1], 100.0)?, num(parts[2], 100.0)?);
            Rgba { r, g, b, a: alpha }
        }
        "oklch" => {
            let l = num(parts[0], 1.0)?;
            let ch = parts[1].parse::<f64>().ok()?;
            let h = parts[2].trim_end_matches("deg").parse::<f64>().ok()?;
            let (r, g, b) = oklch_to_rgb(l, ch, h);
            Rgba { r, g, b, a: alpha }
        }
        _ => return None,
    };
    let ok = |x: f64| (-0.0001..=1.0001).contains(&x);
    (ok(c.r) && ok(c.g) && ok(c.b) && ok(c.a)).then_some(c)
}

/// "50%" -> 0.5; "128" with scale 255 -> 0.502.
fn num(p: &str, scale: f64) -> Option<f64> {
    match p.strip_suffix('%') {
        Some(v) => v.parse::<f64>().ok().map(|x| x / 100.0),
        None => p.parse::<f64>().ok().map(|x| x / scale),
    }
}

fn hex(h: &str) -> Option<Rgba> {
    if !h.chars().all(|c| c.is_ascii_hexdigit()) {
        return None;
    }
    let expand: String = match h.len() {
        3 | 4 => h.chars().flat_map(|c| [c, c]).collect(),
        6 | 8 => h.to_string(),
        _ => return None,
    };
    let byte = |i: usize| {
        u8::from_str_radix(&expand[i..i + 2], 16)
            .ok()
            .map(|v| v as f64 / 255.0)
    };
    Some(Rgba {
        r: byte(0)?,
        g: byte(2)?,
        b: byte(4)?,
        a: if expand.len() == 8 { byte(6)? } else { 1.0 },
    })
}

fn hsl_to_rgb(h: f64, s: f64, l: f64) -> (f64, f64, f64) {
    let k = |n: f64| (n + h / 30.0).rem_euclid(12.0);
    let a = s * l.min(1.0 - l);
    let f = |n: f64| l - a * (k(n) - 3.0).min(9.0 - k(n)).clamp(-1.0, 1.0);
    (f(0.0), f(8.0), f(4.0))
}

fn rgb_to_hsl(c: Rgba) -> (f64, f64, f64) {
    let max = c.r.max(c.g).max(c.b);
    let min = c.r.min(c.g).min(c.b);
    let l = (max + min) / 2.0;
    let d = max - min;
    if d < 1e-9 {
        return (0.0, 0.0, l);
    }
    let s = d / (1.0 - (2.0 * l - 1.0).abs());
    let h = if max == c.r {
        ((c.g - c.b) / d).rem_euclid(6.0)
    } else if max == c.g {
        (c.b - c.r) / d + 2.0
    } else {
        (c.r - c.g) / d + 4.0
    };
    (h * 60.0, s, l)
}

fn to_linear(c: f64) -> f64 {
    if c <= 0.04045 {
        c / 12.92
    } else {
        ((c + 0.055) / 1.055).powf(2.4)
    }
}

fn from_linear(c: f64) -> f64 {
    if c <= 0.0031308 {
        c * 12.92
    } else {
        1.055 * c.powf(1.0 / 2.4) - 0.055
    }
}

/// sRGB -> OKLCH (Björn Ottosson's OKLab matrices).
fn rgb_to_oklch(c: Rgba) -> (f64, f64, f64) {
    let (r, g, b) = (to_linear(c.r), to_linear(c.g), to_linear(c.b));
    let l = (0.4122214708 * r + 0.5363325363 * g + 0.0514459929 * b).cbrt();
    let m = (0.2119034982 * r + 0.6806995451 * g + 0.1073969566 * b).cbrt();
    let s = (0.0883024619 * r + 0.2817188376 * g + 0.6299787005 * b).cbrt();
    let ll = 0.2104542553 * l + 0.7936177850 * m - 0.0040720468 * s;
    let a = 1.9779984951 * l - 2.4285922050 * m + 0.4505937099 * s;
    let bb = 0.0259040371 * l + 0.7827717662 * m - 0.8086757660 * s;
    let ch = (a * a + bb * bb).sqrt();
    let h = if ch < 1e-4 {
        0.0
    } else {
        bb.atan2(a).to_degrees().rem_euclid(360.0)
    };
    (ll, ch, h)
}

fn oklch_to_rgb(l: f64, ch: f64, h: f64) -> (f64, f64, f64) {
    let (a, b) = (ch * h.to_radians().cos(), ch * h.to_radians().sin());
    let l_ = (l + 0.3963377774 * a + 0.2158037573 * b).powi(3);
    let m_ = (l - 0.1055613458 * a - 0.0638541728 * b).powi(3);
    let s_ = (l - 0.0894841775 * a - 1.2914855480 * b).powi(3);
    let r = 4.0767416621 * l_ - 3.3077115913 * m_ + 0.2309699292 * s_;
    let g = -1.2684380046 * l_ + 2.6097574011 * m_ - 0.3413193965 * s_;
    let bl = -0.0041960863 * l_ - 0.7034186147 * m_ + 1.7076147010 * s_;
    (from_linear(r), from_linear(g), from_linear(bl))
}

fn byte(x: f64) -> u8 {
    (x.clamp(0.0, 1.0) * 255.0).round() as u8
}

pub fn to_hex(c: Rgba) -> String {
    let base = format!("#{:02x}{:02x}{:02x}", byte(c.r), byte(c.g), byte(c.b));
    if c.a < 0.999 {
        format!("{base}{:02x}", byte(c.a))
    } else {
        base
    }
}

fn alpha_suffix(c: Rgba) -> String {
    if c.a < 0.999 {
        format!(" / {}", (c.a * 100.0).round() / 100.0)
    } else {
        String::new()
    }
}

pub fn to_rgb(c: Rgba) -> String {
    format!(
        "rgb({} {} {}{})",
        byte(c.r),
        byte(c.g),
        byte(c.b),
        alpha_suffix(c)
    )
}

pub fn to_hsl(c: Rgba) -> String {
    let (h, s, l) = rgb_to_hsl(c);
    format!(
        "hsl({} {}% {}%{})",
        h.round(),
        (s * 100.0).round(),
        (l * 100.0).round(),
        alpha_suffix(c)
    )
}

pub fn to_oklch(c: Rgba) -> String {
    let (l, ch, h) = rgb_to_oklch(c);
    format!(
        "oklch({:.1}% {:.3} {:.1}{})",
        l * 100.0,
        ch,
        h,
        alpha_suffix(c)
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn notations_round_trip() {
        let c = parse("#ff8800").unwrap();
        assert_eq!(to_hex(c), "#ff8800");
        assert_eq!(to_rgb(c), "rgb(255 136 0)");
        assert_eq!(to_hsl(c), "hsl(32 100% 50%)");
        assert_eq!(to_hex(parse(&to_hsl(c)).unwrap()), "#ff8800");
        assert_eq!(to_hex(parse(&to_oklch(c)).unwrap()), "#ff8800");
        assert_eq!(to_hex(parse("rgb(255, 136, 0)").unwrap()), "#ff8800");
        assert_eq!(to_hex(parse("#f80").unwrap()), "#ff8800");
        assert_eq!(to_hex(parse("rgba(0 0 0 / 50%)").unwrap()), "#00000080");
        assert_eq!(
            to_oklch(parse("#ffffff").unwrap()),
            "oklch(100.0% 0.000 0.0)"
        );
    }

    #[test]
    fn rejects_non_colours() {
        for s in ["#ggg", "#12345", "rgb(300 0 0)", "hello", "rgb(1 2)"] {
            assert!(parse(s).is_none(), "{s}");
        }
    }
}
