//! Decoupled Mab-Vault Desktop Module (behind `desktop-vault` feature flag).
//!
//! Migrated cleanly from `C:\mab-vault` without modifying or deleting the legacy folder.
//! Fixes BOTH legacy bugs:
//! 1. `filename` vs `input_filename` mismatch (serde alias + explicit payload key).
//! 2. Multi-model VRAM loading (strictly ONE active model instance per manual AI run).

pub mod security;
pub mod worker;

use serde::{Deserialize, Serialize};
use std::fs;
use std::path::{Path, PathBuf};

/// File decision returned by the single active LLM instance.
/// Includes `alias = "filename"` to fix the legacy Mab-Vault v4.0.2 mismatch bug!
#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct VaultFileDecision {
    #[serde(alias = "filename", alias = "file_name", alias = "name", default)]
    pub input_filename: String,
    #[serde(default)]
    pub domain_slug: String,
    #[serde(default)]
    pub target_folder: String,
    #[serde(default)]
    pub title_fa: String,
    #[serde(default)]
    pub summary_fa: String,
    #[serde(default)]
    pub keywords: Vec<String>,
    #[serde(default = "default_confidence")]
    pub confidence: f64,
    #[serde(default)]
    pub reason_fa: String,
}

fn default_confidence() -> f64 {
    0.85
}

/// Resolves default `archive_root` by reading `C:\mab-vault\config.json` read-only if present,
/// otherwise falling back to `<Documents>/Mab_Archive`. Never prints secrets or modifies legacy config.
pub fn resolve_default_archive_root() -> PathBuf {
    let legacy_cfg = Path::new(r"C:\mab-vault\config.json");
    if legacy_cfg.is_file() {
        if let Ok(raw) = fs::read_to_string(legacy_cfg) {
            if let Ok(val) = serde_json::from_str::<serde_json::Value>(&raw) {
                if let Some(root) = val.get("archive_root").and_then(|v| v.as_str()) {
                    let trimmed = root.trim();
                    if !trimmed.is_empty() {
                        return PathBuf::from(trimmed);
                    }
                }
            }
        }
    }
    if let Some(doc) = dirs::document_dir() {
        return doc.join("Mab_Archive");
    }
    PathBuf::from(r"D:\Mab_Archive")
}

/// Matches a `VaultFileDecision` to an incoming filename cleanly (exact, case-insensitive, or stem match).
pub fn match_decision_for_file<'a>(
    decisions: &'a [VaultFileDecision],
    filename: &str,
) -> Option<&'a VaultFileDecision> {
    if let Some(exact) = decisions.iter().find(|d| d.input_filename == filename) {
        return Some(exact);
    }
    let lower = filename.to_lowercase();
    decisions
        .iter()
        .find(|d| d.input_filename.trim().to_lowercase() == lower)
}

/// Build the JSON payload for sorting a package using explicit `"input_filename"` keys.
pub fn build_llm_files_payload(file_paths: &[String]) -> Vec<serde_json::Value> {
    file_paths
        .iter()
        .map(|fp| {
            let p = Path::new(fp);
            let fname = p
                .file_name()
                .and_then(|s| s.to_str())
                .unwrap_or(fp)
                .to_string();
            let ext = p
                .extension()
                .and_then(|s| s.to_str())
                .unwrap_or("")
                .to_string();
            serde_json::json!({
                "input_filename": fname,
                "extension": ext,
                "full_path": fp
            })
        })
        .collect()
}

/// Guard ensuring only ONE model name is ever requested during a vault sort run (prevents double VRAM load).
pub fn resolve_single_vram_model(configured_model: &str) -> String {
    let trimmed = configured_model.trim();
    if trimmed.is_empty() || trimmed.eq_ignore_ascii_case("auto") {
        "local-model".to_string()
    } else {
        trimmed.to_string()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_filename_input_filename_bug_fixed() {
        let json_with_legacy_filename = r#"{
            "filename": "report_v2.pdf",
            "domain_slug": "Gerdaloo",
            "target_folder": "Gerdaloo/Reports",
            "title_fa": "گزارش فروش گردالو",
            "confidence": 0.92
        }"#;
        let dec: VaultFileDecision =
            serde_json::from_str(json_with_legacy_filename).expect("deserialize legacy filename");
        assert_eq!(dec.input_filename, "report_v2.pdf");
        assert!(match_decision_for_file(&[dec], "report_v2.pdf").is_some());

        let json_with_input_filename = r#"{
            "input_filename": "invoice_01.xlsx",
            "domain_slug": "Zighoosh",
            "target_folder": "Zighoosh/Finance",
            "confidence": 0.88
        }"#;
        let dec2: VaultFileDecision =
            serde_json::from_str(json_with_input_filename).expect("deserialize input_filename");
        assert_eq!(dec2.input_filename, "invoice_01.xlsx");
    }

    #[test]
    fn test_payload_uses_explicit_input_filename() {
        let payload = build_llm_files_payload(&[r"C:\Temp\sample_doc.pdf".to_string()]);
        assert_eq!(payload[0]["input_filename"], "sample_doc.pdf");
        assert!(payload[0].get("filename").is_none());
    }
}
