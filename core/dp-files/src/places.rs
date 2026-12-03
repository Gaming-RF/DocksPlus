//! Places: file kinds by extension, XDG user folders (Desktop, Documents, Downloads…), home.

use std::path::{Path, PathBuf};

/// File kind from the extension (lowercase); folders are decided by the caller.
pub fn kind_of(name: &str) -> &'static str {
    let ext = name
        .rsplit_once('.')
        .map(|(_, e)| e.to_ascii_lowercase())
        .unwrap_or_default();
    match ext.as_str() {
        "png" | "jpg" | "jpeg" | "gif" | "webp" | "svg" | "heic" | "avif" | "bmp" | "tiff" => {
            "image"
        }
        "mp4" | "mkv" | "mov" | "webm" | "avi" => "video",
        "mp3" | "flac" | "ogg" | "opus" | "wav" | "m4a" | "aac" => "audio",
        "pdf" | "doc" | "docx" | "odt" | "txt" | "md" | "rtf" | "xls" | "xlsx" | "ods" | "ppt"
        | "pptx" | "odp" | "epub" => "document",
        "zip" | "tar" | "gz" | "xz" | "zst" | "bz2" | "7z" | "rar" | "deb" | "rpm"
        | "flatpakref" | "appimage" | "iso" => "archive",
        "rs" | "py" | "js" | "ts" | "json" | "toml" | "yaml" | "yml" | "sh" | "c" | "h" | "cpp"
        | "go" | "java" | "html" | "css" => "code",
        _ => "other",
    }
}

pub fn home() -> PathBuf {
    PathBuf::from(std::env::var_os("HOME").unwrap_or_default())
}

/// An XDG user folder by key (DESKTOP, DOCUMENTS, DOWNLOAD, MUSIC, PICTURES, VIDEOS), else ~/<fallback>.
pub fn user_dir(key: &str, fallback: &str) -> PathBuf {
    let home = home();
    let config = std::env::var_os("XDG_CONFIG_HOME")
        .map(PathBuf::from)
        .unwrap_or_else(|| home.join(".config"));
    std::fs::read_to_string(config.join("user-dirs.dirs"))
        .ok()
        .and_then(|s| parse_user_dirs(&s, key, &home))
        .unwrap_or_else(|| home.join(fallback))
}

/// Pure: the XDG_<key>_DIR line of user-dirs.dirs ("$HOME/..." or absolute).
pub fn parse_user_dirs(s: &str, key: &str, home: &Path) -> Option<PathBuf> {
    let prefix = format!("XDG_{key}_DIR=");
    let v = s
        .lines()
        .find_map(|l| l.trim().strip_prefix(prefix.as_str()))?
        .trim()
        .trim_matches('"');
    match v.strip_prefix("$HOME") {
        Some(rest) => Some(home.join(rest.trim_start_matches('/'))),
        None if v.starts_with('/') => Some(PathBuf::from(v)),
        None => None,
    }
}

/// The sidebar's Favorites, in order (name, path).
pub fn favorites() -> Vec<(&'static str, PathBuf)> {
    vec![
        ("Home", home()),
        ("Desktop", user_dir("DESKTOP", "Desktop")),
        ("Documents", user_dir("DOCUMENTS", "Documents")),
        ("Downloads", user_dir("DOWNLOAD", "Downloads")),
        ("Pictures", user_dir("PICTURES", "Pictures")),
        ("Music", user_dir("MUSIC", "Music")),
    ]
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn user_dirs_and_kinds() {
        let home = Path::new("/home/me");
        let s =
            "# c\nXDG_DESKTOP_DIR=\"$HOME/Bureau\"\nXDG_DOWNLOAD_DIR=\"$HOME/Téléchargements\"\n";
        assert_eq!(
            parse_user_dirs(s, "DOWNLOAD", home),
            Some(PathBuf::from("/home/me/Téléchargements"))
        );
        assert_eq!(
            parse_user_dirs(s, "DESKTOP", home),
            Some(PathBuf::from("/home/me/Bureau"))
        );
        assert_eq!(
            parse_user_dirs("XDG_DOWNLOAD_DIR=\"/data/dl\"", "DOWNLOAD", home),
            Some(PathBuf::from("/data/dl"))
        );
        assert_eq!(parse_user_dirs(s, "MUSIC", home), None);
        assert_eq!(kind_of("A.PNG"), "image");
        assert_eq!(kind_of("Makefile"), "other");
    }
}
