# Mab-Compass Architecture & Android Sync Contract (`ARCHITECTURE_SYNC.md`)

> Purpose: Keep the Git repository clean and platform-independent so **Google AI Studio** can build the **Android Companion App** (Voice Notes, Notebooks, Composite Handwritten Scans, Personal Item Catalog) that syncs over local Wi-Fi LAN with the Windows Desktop app **without** pulling in Windows-specific Explorer / `Mab-Vault` dependencies.

---

## 1. Platform Boundary & Feature Flags

| Layer | Path | Android Compatible? | Purpose |
| :--- | :--- | :---: | :--- |
| **Core Data & Models** | `src-tauri/src/models.rs` | YES | Shared JSON/SQLite structs with `sync_version`, `device_id`, `deleted_at` |
| **SQLite Schema (v5.0)** | `src-tauri/src/db/schema.rs` | YES | Core tables + FTS5 + v5.0 Notebooks, Catalog, ASR checkpoints |
| **Native Offline STT** | `src-tauri/src/mab_asr/` | YES (pure Rust) | `tinyasr` + `silero_vad.onnx` + Persian ZWNJ normalizer (NO Python, NO VoxaLocal GUI) |
| **UI Core (Shared Concepts)** | `src/components/NotebooksView.tsx`, `ItemCatalogView.tsx`, `QuickCaptureModal.tsx` | YES (web/mobile friendly) | Offline capture & manual AI queue lock |
| **Desktop-Only Vault Module** | `src-tauri/src/modules/vault/` | NO (Feature: `desktop-vault`) | Windows File Explorer right-click sorting, SHA-256 dedup, `.md` index |
| **Windows Shell Scripts** | `scripts/windows/*.ps1` | NO (Desktop only) | `HKCU` right-click menu installer/uninstaller (no Admin required) |

### Cargo Feature Boundary Verification
```bash
# Full Windows desktop build (includes Mab-Vault Explorer module)
cargo check --manifest-path src-tauri/Cargo.toml

# Core build without desktop-only Mab-Vault (target architecture for Android)
cargo check --manifest-path src-tauri/Cargo.toml --no-default-features
```

---

## 2. Core Design Rule: Manual AI Queue Lock (CRITICAL)

- **Zero automatic AI execution:** Opening the app, saving text/voice notes, attaching scanned images, or creating catalog items **never** calls a local LLM or Antigravity CLI automatically.
- All records default to `ai_status = "LOCAL_ONLY"`.
- Only explicit user action (**«شروع ارسال صف هوش مصنوعی»**) drains the queue on the Desktop host (which loads **exactly ONE** local model instance into VRAM per run).

---

## 3. Sync-Ready Database Schema (SQLite v5.0)

Every syncable table includes:
- `id TEXT PRIMARY KEY` (globally unique prefix + UUID fragment, e.g. `NB-...`, `NBE-...`, `COL-...`, `ITM-...`)
- `sync_version INTEGER NOT NULL DEFAULT 1` (monotonically incremented on each local update)
- `device_id TEXT NOT NULL DEFAULT 'desktop'` (`'desktop'` | `'android-<short>'`)
- `deleted_at TEXT NULL` (soft-delete tombstone for conflict-safe sync)
- `created_at TEXT NOT NULL`, `updated_at TEXT NOT NULL` (RFC-3339 timestamps)

### 3.1 `notebooks`
```json
{
  "id": "NB-GERDALO",
  "project_id": null,
  "title": "گردالو",
  "description": "دفترچه یادداشت‌ها، اسکن‌ها و ایده‌های پروژه گردالو",
  "color_hex": "#6366F1",
  "icon": "notebook",
  "sync_version": 1,
  "device_id": "desktop",
  "deleted_at": null,
  "created_at": "2026-12-27T17:00:00+03:30",
  "updated_at": "2026-12-27T17:00:00+03:30"
}
```

### 3.2 `notebook_entries` (+ FTS5 `notebook_entries_fts`)
Supports `TEXT`, `VOICE`, `COMPOSITE_SCAN` (handwritten image + user read-aloud audio + transcript), and `FILE`.
```json
{
  "id": "NBE-1A2B3C4D",
  "notebook_id": "NB-GERDALO",
  "entry_type": "COMPOSITE_SCAN",
  "title": "صفحه ۳ دفترچه ایده‌ها",
  "text_content": "خلاصه دستی",
  "transcript_text": "متن تبدیل‌شده از صدای روخوانی کاربر...",
  "image_path": "media/images/images_20261227_170100_a1b2c3.png",
  "audio_path": "media/audio/voice_20261227_170125_d4e5f6.wav",
  "ai_status": "LOCAL_ONLY",
  "ai_summary": "",
  "tags": ["معماری", "اسکن"],
  "sync_version": 1,
  "device_id": "desktop",
  "deleted_at": null
}
```

### 3.3 `item_collections` & `catalog_items` (Reference: Wardrobe / کمد لباس)
```json
{
  "id": "ITM-W1",
  "collection_id": "COL-WARDROBE-SAMPLE",
  "title": "پیراهن لینن سرمه‌ای",
  "image_path": "media/images/shirt.jpg",
  "audio_path": null,
  "raw_note": "پیراهن نخی-لینن مناسب جلسه کاری",
  "transcript_text": "",
  "category": "رویی",
  "attributes_json": "{\"color\":\"سرمه‌ای\",\"season\":[\"بهار\",\"تابستان\"],\"style\":\"کژوال رسمی\"}",
  "ai_status": "LOCAL_ONLY",
  "sync_version": 1,
  "device_id": "desktop"
}
```

### 3.4 `vault_sort_packages` (Desktop-only execution, read-only metadata sync optional)
Tracks Windows File Explorer right-click sort bundles (`file_paths` + `audio_path` + `transcript_text` -> `target_archive_dir` + `_INDEX_<id>.md` linked to `notebook_id`).

---

## 4. Wi-Fi LAN Sync Protocol (Mobile ↔ Desktop)

1. **Discovery & Pairing**
   - Desktop exposes an optional LAN server (default port `48771`, toggled ON only by the user) with a 6-digit pairing PIN / QR code exchanging a random bearer token (`Authorization: Bearer <token>`).
2. **Pull Incremental Changes**
   - `GET /sync/changes?since=<last_sync_version>`
   - Returns `{ "server_version": 42, "notebooks": [...], "notebook_entries": [...], "item_collections": [...], "catalog_items": [...] }` including soft-deleted tombstones (`deleted_at != null`).
3. **Push Offline Changes**
   - `POST /sync/push`
   - Body: `{ "device_id": "android-01", "changes": { ... } }`
   - Conflict Resolution: **Last-Write-Wins (LWW)** per row by `updated_at` (server assigns next monotonic `sync_version`).
4. **Media Transfer (Content-Addressed / Idempotent)**
   - `POST /sync/media` (multipart upload for `.jpg/.png/.wav/.m4a`, returns relative canonical path)
   - `GET /sync/media/<relative_path>` (streams binary asset for offline caching on Android)

---

## 5. Android App Scope (Google AI Studio Prompt Checklist)

When handing this repo to Google AI Studio to build the Android app, include:
1. Quick Voice Capture screen (records offline + saves to Notebook Inbox).
2. Composite Handwritten Scan screen (camera photo + read-aloud audio recording + optional note).
3. Notebooks browser & offline search.
4. Personal Item Catalog (camera photo + category + attributes + Wardrobe query).
5. Wi-Fi LAN Sync settings screen (QR/token pair + manual "Sync Now" button).
6. **Exclude:** Windows Explorer context menu, `Mab-Vault` file mover, and local GPU LLM execution (all AI processing runs manually on Desktop).
