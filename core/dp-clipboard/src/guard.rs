//! Guard: refuses copies from password managers or marked secret/transient by the source (catalog/clipboard.toml).

use crate::catalog;

/// Some(reason) when the copy must never be stored.
pub fn refuse(source_app: &str, types: &[String]) -> Option<&'static str> {
    let c = catalog();
    let app = source_app.to_lowercase();
    if !app.is_empty() && c.password_managers.iter().any(|p| app.contains(p.as_str())) {
        return Some("password manager");
    }
    let concealed = types
        .iter()
        .any(|t| c.concealed_types.iter().any(|x| t.eq_ignore_ascii_case(x)));
    concealed.then_some("marked secret by source")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ordinary_apps_pass() {
        assert_eq!(refuse("org.gnome.TextEditor", &["text/plain".into()]), None);
        assert_eq!(refuse("", &[]), None);
        assert!(refuse("KeePassXC", &[]).is_some());
        assert!(refuse("x", &["org.nspasteboard.ConcealedType".into()]).is_some());
    }
}
