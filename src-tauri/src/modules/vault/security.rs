use sha2::{Digest, Sha256};
use std::fs::{self, File};
use std::io::Read;
use std::path::{Path, PathBuf};

/// Sanitizes any folder segment into a safe filesystem name while keeping ASCII & Persian characters.
pub fn sanitize_segment(raw: &str) -> String {
    let mut s = String::new();
    let mut prev_sep = false;
    for ch in raw.chars() {
        if ch.is_ascii_alphanumeric() || ch == '_' || ch == '-' || ch > '\u{0600}' {
            s.push(ch);
            prev_sep = false;
        } else if !prev_sep && !s.is_empty() {
            s.push('_');
            prev_sep = true;
        }
    }
    let trimmed = s.trim_matches(|c| c == '_' || c == '-' || c == '.').to_string();
    if trimmed.is_empty() {
        "Misc_Folder".to_string()
    } else {
        trimmed.chars().take(64).collect()
    }
}

/// Sanitizes a relative folder path rejecting traversal segments (`.` and `..`).
pub fn sanitize_relative_folder(raw: &str) -> String {
    let parts: Vec<String> = raw
        .replace('\\', "/")
        .split('/')
        .filter(|seg| !seg.is_empty() && *seg != "." && *seg != "..")
        .map(sanitize_segment)
        .collect();
    if parts.is_empty() {
        "Personal/Inbox_Sorted".to_string()
    } else {
        parts.join("/")
    }
}

/// Computes SHA-256 hex digest in 64KB chunks.
pub fn compute_sha256(path: &Path) -> Result<String, String> {
    let mut file = File::open(path).map_err(|e| format!("خطا در باز کردن فایل {}: {}", path.display(), e))?;
    let mut hasher = Sha256::new();
    let mut buf = [0u8; 65536];
    loop {
        let n = file.read(&mut buf).map_err(|e| e.to_string())?;
        if n == 0 {
            break;
        }
        hasher.update(&buf[..n]);
    }
    Ok(hex::encode(hasher.finalize()))
}

/// Conflict-safe destination path: appends `_copy1`, `_copy2`, etc. (Zero-Overwrite guarantee).
pub fn conflict_safe_path(dest: &Path) -> PathBuf {
    if !dest.exists() {
        return dest.to_path_buf();
    }
    let parent = dest.parent().unwrap_or_else(|| Path::new("."));
    let stem = dest.file_stem().and_then(|s| s.to_str()).unwrap_or("file");
    let ext = dest.extension().and_then(|s| s.to_str()).unwrap_or("");
    for i in 1..10_000 {
        let candidate = if ext.is_empty() {
            parent.join(format!("{}_copy{}", stem, i))
        } else {
            parent.join(format!("{}_copy{}.{}", stem, i, ext))
        };
        if !candidate.exists() {
            return candidate;
        }
    }
    parent.join(format!("{}_{}", stem, uuid::Uuid::new_v4()))
}

/// Cross-device safe move (rename first, fallback to copy + remove source).
/// Zero-Delete rule: only called on user-selected incoming files into verified archive destination.
pub fn safe_move_file(src: &Path, dst: &Path) -> Result<(), String> {
    if let Some(parent) = dst.parent() {
        fs::create_dir_all(parent).map_err(|e| format!("خطا در ساخت پوشه مقصد: {}", e))?;
    }
    if fs::rename(src, dst).is_ok() {
        return Ok(());
    }
    fs::copy(src, dst).map_err(|e| format!("خطا در کپی فایل به آرشیو: {}", e))?;
    fs::remove_file(src).map_err(|e| format!("خطا در انتقال فایل مبدا: {}", e))?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_conflict_safe_and_traversal_sanitization() {
        let tmp = tempfile::tempdir().unwrap();
        let p = tmp.path().join("note.txt");
        fs::write(&p, "hello").unwrap();
        let safe = conflict_safe_path(&p);
        assert_ne!(safe, p);
        assert!(safe.file_name().unwrap().to_string_lossy().contains("_copy1"));

        let cleaned = sanitize_relative_folder("../../Windows/System32/../Gerdaloo/Reports");
        assert!(!cleaned.contains(".."));
        assert!(cleaned.contains("Gerdaloo/Reports"));
    }
}
