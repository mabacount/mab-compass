use super::security::{compute_sha256, conflict_safe_path, safe_move_file, sanitize_relative_folder};
use crate::models::{VaultSortPackage, VaultSortResult};
use chrono::Local;
use std::collections::HashSet;
use std::fs;
use std::path::{Path, PathBuf};

/// Infers a clean relative archive folder deterministically from user voice transcript + note
/// when running offline without an LLM call (or as fallback).
pub fn infer_archive_folder_from_voice(voice_text: &str, user_note: &str) -> String {
    let combined = format!("{} {}", voice_text, user_note).to_lowercase();
    let date_tag = Local::now().format("%Y-%m").to_string();

    if combined.contains("گردالو") || combined.contains("gerdalo") {
        format!("Gerdaloo/{}", date_tag)
    } else if combined.contains("زیگهوش") || combined.contains("zighoosh") {
        format!("Zighoosh/{}", date_tag)
    } else if combined.contains("ایران اویل") || combined.contains("ایراناویل") || combined.contains("iranoil") {
        format!("Zighoosh/IranOilJob/{}", date_tag)
    } else if combined.contains("مب او اس") || combined.contains("مب‌اواس") || combined.contains("mabos") || combined.contains("کمپس") {
        format!("MabOs/{}", date_tag)
    } else if combined.contains("مالی") || combined.contains("فاکتور") || combined.contains("قرارداد") {
        format!("Finance/{}", date_tag)
    } else if combined.contains("شخصی") || combined.contains("کمد") || combined.contains("لباس") {
        format!("Personal/{}", date_tag)
    } else {
        format!("Inbox_Sorted/{}", date_tag)
    }
}

/// Extracts concise search keywords from Persian/English voice transcript + filenames.
pub fn extract_keywords(voice_text: &str, file_names: &[String]) -> Vec<String> {
    let stop_words: HashSet<&str> = [
        "و", "در", "به", "از", "که", "را", "این", "آن", "برای", "با", "یک", "های", "است", "شد", "بود",
        "the", "and", "for", "with", "this", "that", "from", "file", "files",
    ]
    .into_iter()
    .collect();

    let mut seen = HashSet::new();
    let mut out = Vec::new();
    for token in voice_text
        .split(|c: char| !c.is_alphanumeric() && c != '\u{200c}' && c != '_')
        .chain(
            file_names
                .iter()
                .flat_map(|f| f.split(|c: char| !c.is_alphanumeric() && c != '_')),
        )
    {
        let clean = token.trim().to_lowercase();
        if clean.chars().count() < 3 || stop_words.contains(clean.as_str()) {
            continue;
        }
        if seen.insert(clean.clone()) {
            out.push(clean);
        }
        if out.len() >= 14 {
            break;
        }
    }
    out
}

/// Executes a Vault Sort Package in a decoupled worker:
/// 1. Validates destination folder inside `archive_root`.
/// 2. Detects exact duplicates via SHA-256 and parks them safely in `_Trash_Candidates` (Zero-Delete).
/// 3. Moves files safely using `conflict_safe_path` (Zero-Overwrite).
/// 4. Writes a rich Markdown Index/Access file (`_INDEX_<id>.md`) describing the files using
///    the user's voice transcript, archive date, search keywords, and optional Notebook link.
pub fn execute_vault_sort_package(
    archive_root: &Path,
    pkg: &VaultSortPackage,
    suggested_rel_folder: Option<&str>,
    notebook_title: Option<&str>,
    ai_summary_opt: Option<&str>,
) -> Result<VaultSortResult, String> {
    let rel = suggested_rel_folder
        .map(sanitize_relative_folder)
        .unwrap_or_else(|| infer_archive_folder_from_voice(&pkg.transcript_text, &pkg.user_note));
    let target_dir = archive_root.join(&rel);
    fs::create_dir_all(&target_dir)
        .map_err(|e| format!("خطا در ساخت پوشه آرشیو {}: {}", target_dir.display(), e))?;
    let trash_dir = archive_root.join("_Trash_Candidates");

    let mut seen_hashes: HashSet<String> = HashSet::new();
    let mut moved_entries: Vec<(String, String, String)> = Vec::new();
    let mut file_names: Vec<String> = Vec::new();
    let mut parked_duplicates = 0usize;
    let mut warnings = Vec::new();

    for src_str in &pkg.file_paths {
        let src = Path::new(src_str);
        if !src.is_file() {
            warnings.push(format!("فایل یافت نشد و رد شد: {}", src_str));
            continue;
        }
        let fname = src
            .file_name()
            .and_then(|s| s.to_str())
            .unwrap_or("file")
            .to_string();
        file_names.push(fname.clone());

        let hash = compute_sha256(src).unwrap_or_default();
        if !hash.is_empty() && !seen_hashes.insert(hash.clone()) {
            fs::create_dir_all(&trash_dir).map_err(|e| e.to_string())?;
            let dup_dst = conflict_safe_path(&trash_dir.join(&fname));
            safe_move_file(src, &dup_dst)?;
            parked_duplicates += 1;
            moved_entries.push((fname, dup_dst.to_string_lossy().to_string(), "DUPLICATE_PARKED".to_string()));
            continue;
        }

        let dst = conflict_safe_path(&target_dir.join(&fname));
        safe_move_file(src, &dst)?;
        moved_entries.push((fname, dst.to_string_lossy().to_string(), "ARCHIVED".to_string()));
    }

    // Archive optional voice explanation alongside the folder index
    let mut archived_audio_str: Option<String> = None;
    if let Some(ref audio_src) = pkg.audio_path {
        let ap = Path::new(audio_src);
        if ap.is_file() {
            let afname = ap.file_name().and_then(|s| s.to_str()).unwrap_or("voice.wav");
            let adst = conflict_safe_path(&target_dir.join(format!("_voice_{}", afname)));
            if fs::copy(ap, &adst).is_ok() {
                archived_audio_str = Some(adst.to_string_lossy().to_string());
            }
        }
    }

    let now_display = Local::now().format("%Y-%m-%d %H:%M").to_string();
    let keywords = extract_keywords(&format!("{} {}", pkg.transcript_text, pkg.user_note), &file_names);
    let summary_block = ai_summary_opt
        .filter(|s| !s.trim().is_empty())
        .or_else(|| {
            if !pkg.transcript_text.trim().is_empty() {
                Some(pkg.transcript_text.as_str())
            } else if !pkg.user_note.trim().is_empty() {
                Some(pkg.user_note.as_str())
            } else {
                None
            }
        })
        .unwrap_or("توضیحات صوتی ثبت نشده است.");

    let mut md = String::new();
    md.push_str(&format!("# راهنمای دسترسی آرشیو — {}\n\n", pkg.id));
    md.push_str(&format!(
        "> **تاریخ آرشیو:** `{}` | **مسیر:** `{}` | **تعداد فایل‌ها:** `{}`\n",
        now_display,
        target_dir.to_string_lossy(),
        moved_entries.len()
    ));
    if let Some(nb) = notebook_title {
        md.push_str(&format!("> **دفترچه مرتبط در Mab-Compass:** `{}`\n", nb));
    }
    if let Some(ref ap) = archived_audio_str {
        md.push_str(&format!("> **فایل صوتی توضیح کاربر:** `{}`\n", ap));
    }
    md.push_str("\n## توضیحات کاربر (متن تبدیل‌شده از صوت)\n");
    md.push_str(&format!("{}\n\n", summary_block.trim()));
    if !pkg.user_note.trim().is_empty() && pkg.user_note.trim() != summary_block.trim() {
        md.push_str(&format!("**یادداشت تکمیلی:** {}\n\n", pkg.user_note.trim()));
    }
    md.push_str("## کلیدواژه‌های جست‌وجو\n");
    if keywords.is_empty() {
        md.push_str("*(کلیدواژه‌ای استخراج نشد)*\n\n");
    } else {
        md.push_str(&keywords.iter().map(|k| format!("`#{}`", k)).collect::<Vec<_>>().join(" "));
        md.push_str("\n\n");
    }
    md.push_str("## فهرست فایل‌های مرتب‌شده\n");
    for (fname, dst, status) in &moved_entries {
        md.push_str(&format!("- **{}** — `{}` (`{}`)\n", fname, dst, status));
    }

    let index_path: PathBuf = conflict_safe_path(&target_dir.join(format!("_INDEX_{}.md", pkg.id)));
    fs::write(&index_path, md)
        .map_err(|e| format!("خطا در ساخت فایل راهنمای .md: {}", e))?;

    let mut updated_pkg = pkg.clone();
    updated_pkg.target_archive_dir = Some(target_dir.to_string_lossy().to_string());
    updated_pkg.index_md_path = Some(index_path.to_string_lossy().to_string());
    updated_pkg.status = "SORTED".to_string();
    updated_pkg.ai_summary = summary_block.chars().take(400).collect();
    updated_pkg.updated_at = Local::now().to_rfc3339();

    Ok(VaultSortResult {
        package: updated_pkg,
        moved_count: moved_entries.iter().filter(|x| x.2 == "ARCHIVED").count(),
        parked_duplicates,
        index_md_path: index_path.to_string_lossy().to_string(),
        warnings,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_execute_vault_sort_creates_index_md_and_parks_duplicates() {
        let tmp = tempfile::tempdir().unwrap();
        let src_dir = tmp.path().join("src");
        let archive_dir = tmp.path().join("archive");
        fs::create_dir_all(&src_dir).unwrap();

        let f1 = src_dir.join("contract.txt");
        let f2 = src_dir.join("contract_dup.txt");
        let f3 = src_dir.join("notes.txt");
        fs::write(&f1, "قرارداد پروژه گردالو").unwrap();
        fs::write(&f2, "قرارداد پروژه گردالو").unwrap(); // exact SHA-256 duplicate
        fs::write(&f3, "یادداشت جلسه").unwrap();

        let pkg = VaultSortPackage {
            id: "VPKG-TEST".to_string(),
            file_paths: vec![
                f1.to_string_lossy().to_string(),
                f2.to_string_lossy().to_string(),
                f3.to_string_lossy().to_string(),
            ],
            transcript_text: "این فایل‌ها مربوط به قرارداد پروژه گردالو هستند".to_string(),
            ..Default::default()
        };

        let res = execute_vault_sort_package(&archive_dir, &pkg, None, Some("دفترچه گردالو"), None)
            .expect("sort package");
        assert_eq!(res.moved_count, 2);
        assert_eq!(res.parked_duplicates, 1);
        assert!(Path::new(&res.index_md_path).is_file());
        let md = fs::read_to_string(&res.index_md_path).unwrap();
        assert!(md.contains("قرارداد پروژه گردالو"));
        assert!(md.contains("دفترچه گردالو"));
        assert!(archive_dir.join("_Trash_Candidates").exists());
    }
}
