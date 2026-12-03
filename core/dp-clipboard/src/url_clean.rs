//! URL cleaning: splits a link's query and drops tracking parameters (catalog/clipboard.toml tracking_params).

use crate::catalog;

pub fn is_tracking(param: &str) -> bool {
    let p = param.to_ascii_lowercase();
    catalog().tracking_params.iter().any(|t| {
        if t.ends_with('_') {
            p.starts_with(t.as_str())
        } else {
            p == *t
        }
    })
}

/// Query parameter names in the link that are tracking ones (for striking them out in previews).
pub fn tracking_params(url: &str) -> Vec<String> {
    query(url)
        .map(|q| {
            q.split('&')
                .filter_map(|kv| kv.split('=').next())
                .filter(|k| is_tracking(k))
                .map(str::to_string)
                .collect()
        })
        .unwrap_or_default()
}

fn query(url: &str) -> Option<&str> {
    let no_frag = url.split('#').next()?;
    no_frag.split_once('?').map(|(_, q)| q)
}

/// The link without tracking parameters; fragment kept; "?" dropped when nothing is left.
pub fn strip(url: &str) -> String {
    let (main, frag) = match url.split_once('#') {
        Some((m, f)) => (m, Some(f)),
        None => (url, None),
    };
    let mut out = match main.split_once('?') {
        Some((base, q)) => {
            let kept: Vec<&str> = q
                .split('&')
                .filter(|kv| !kv.is_empty() && !is_tracking(kv.split('=').next().unwrap_or("")))
                .collect();
            if kept.is_empty() {
                base.to_string()
            } else {
                format!("{base}?{}", kept.join("&"))
            }
        }
        None => main.to_string(),
    };
    if let Some(f) = frag {
        out.push('#');
        out.push_str(f);
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn strips_tracking() {
        assert_eq!(
            strip("https://x.com/a?id=5&utm_source=nl&utm_medium=mail&fbclid=abc#top"),
            "https://x.com/a?id=5#top"
        );
        assert_eq!(strip("https://x.com/a?utm_campaign=z"), "https://x.com/a");
        assert_eq!(strip("https://x.com/a"), "https://x.com/a");
        assert_eq!(tracking_params("https://y.be/v?si=abc&t=10"), vec!["si"]);
        assert!(!is_tracking("utm")); // prefix needs the underscore
    }
}
