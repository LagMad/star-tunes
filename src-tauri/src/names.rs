//! Rules for file and folder names.

use std::path::Path;

/// Turn any text (e.g. a playlist title) into a safe single folder name.
pub(crate) fn sanitize_name(name: &str) -> String {
    let cleaned: String = name
        .chars()
        .map(|c| if c.is_control() || "<>:\"/\\|?*".contains(c) { '_' } else { c })
        .collect();
    let cleaned: String = cleaned.trim().trim_end_matches('.').chars().take(80).collect();
    let cleaned = cleaned.trim().to_string();
    if cleaned.is_empty() { "Playlist".to_string() } else { cleaned }
}

/// A name for `stem` that no file in `dir` uses (with any of the extensions): "Song", then "Song (2)", ...
pub(crate) fn free_stem(dir: &Path, stem: &str, exts: &[&str]) -> String {
    let taken = |s: &str| exts.iter().any(|e| dir.join(format!("{s}.{e}")).exists());
    if !taken(stem) {
        return stem.to_string();
    }
    (2..)
        .map(|n| format!("{stem} ({n})"))
        .find(|s| !taken(s))
        .unwrap_or_else(|| stem.to_string())
}

/// Reject names Windows can't store, and anything that would escape the current folder.
pub(crate) fn clean_name(name: &str) -> Result<String, String> {
    let n = name.trim();
    if n.is_empty() || n == "." || n == ".." {
        return Err("Enter a name.".to_string());
    }
    if n.chars().any(|c| c.is_control() || "<>:\"/\\|?*".contains(c)) {
        return Err("Names can't contain < > : \" / \\ | ? *".to_string());
    }
    if n.ends_with('.') {
        return Err("Names can't end with a dot.".to_string());
    }
    Ok(n.to_string())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::test_util::TempDir;

    #[test]
    fn folder_names_are_made_safe() {
        assert_eq!(sanitize_name("Best of 2020: Rock/Pop?"), "Best of 2020_ Rock_Pop_");
        assert_eq!(sanitize_name("  ..  "), "Playlist");
        assert_eq!(sanitize_name(&"x".repeat(200)).len(), 80);
    }

    #[test]
    fn free_stem_adds_a_number_only_on_a_clash() {
        let t = TempDir::new("stem");
        assert_eq!(free_stem(&t.0, "Song", &["mp3", "jpg"]), "Song");
        std::fs::write(t.0.join("Song.mp3"), b"x").unwrap();
        assert_eq!(free_stem(&t.0, "Song", &["mp3", "jpg"]), "Song (2)");
        std::fs::write(t.0.join("Song (2).jpg"), b"x").unwrap(); // a taken thumbnail name counts too
        assert_eq!(free_stem(&t.0, "Song", &["mp3", "jpg"]), "Song (3)");
    }

    #[test]
    fn rename_validation() {
        assert!(clean_name("good name.mp3").is_ok());
        assert!(clean_name("a/b").is_err());
        assert!(clean_name("..").is_err());
        assert!(clean_name("name.").is_err());
        assert!(clean_name("   ").is_err());
    }
}
