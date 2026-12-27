import { useCallback, useEffect, useRef, useState } from "react";
import {
  BookOpen,
  Image as ImageIcon,
  Loader2,
  Mic,
  Plus,
  Send,
  Square,
  Trash2,
  Upload,
  Volume2,
} from "lucide-react";
import {
  AsrStatus,
  CompassApi,
  DashboardState,
  Notebook,
  NotebookEntry,
} from "../lib/tauri_api";

interface NotebooksViewProps {
  onDashboardUpdate: (dash: DashboardState) => void;
  onToast: (msg: string) => void;
}

function fileToBase64(file: File): Promise<string> {
  return new Promise((resolve, reject) => {
    const reader = new FileReader();
    reader.onload = () => resolve(String(reader.result || ""));
    reader.onerror = reject;
    reader.readAsDataURL(file);
  });
}

export function NotebooksView({ onDashboardUpdate, onToast }: NotebooksViewProps) {
  const [notebooks, setNotebooks] = useState<Notebook[]>([]);
  const [activeNbId, setActiveNbId] = useState<string | null>(null);
  const [entries, setEntries] = useState<NotebookEntry[]>([]);
  const [asrStatus, setAsrStatus] = useState<AsrStatus | null>(null);
  const [loading, setLoading] = useState(true);

  // Create notebook
  const [showNewNb, setShowNewNb] = useState(false);
  const [nbTitle, setNbTitle] = useState("");
  const [nbDesc, setNbDesc] = useState("");

  // Create entry (supports TEXT | VOICE | COMPOSITE_SCAN)
  const [entryTitle, setEntryTitle] = useState("");
  const [entryText, setEntryText] = useState("");
  const [transcript, setTranscript] = useState("");
  const [savedImagePath, setSavedImagePath] = useState<string | null>(null);
  const [savedImagePreview, setSavedImagePreview] = useState<string | null>(null);
  const [savedAudioPath, setSavedAudioPath] = useState<string | null>(null);
  const [isRecording, setIsRecording] = useState(false);
  const [liveTickText, setLiveTickText] = useState("");
  const [saving, setSaving] = useState(false);
  const pollRef = useRef<number | null>(null);

  // Cached media previews for rendered entries
  const [mediaCache, setMediaCache] = useState<Record<string, string>>({});

  const loadNotebooks = useCallback(async () => {
    try {
      const list = await CompassApi.listNotebooks();
      setNotebooks(list);
      setActiveNbId((prev) => prev && list.some((n) => n.id === prev) ? prev : list[0]?.id ?? null);
    } catch (e) {
      onToast(`خطا در بارگذاری دفترچه‌ها: ${String(e)}`);
    } finally {
      setLoading(false);
    }
  }, [onToast]);

  const loadEntries = useCallback(async (nbId: string | null) => {
    if (!nbId) {
      setEntries([]);
      return;
    }
    try {
      const list = await CompassApi.listNotebookEntries(nbId);
      setEntries(list);
    } catch (e) {
      onToast(`خطا در خواندن یادداشت‌های دفترچه: ${String(e)}`);
    }
  }, [onToast]);

  useEffect(() => {
    void loadNotebooks();
    CompassApi.getAsrStatus().then(setAsrStatus).catch(() => {});
  }, [loadNotebooks]);

  useEffect(() => {
    void loadEntries(activeNbId);
  }, [activeNbId, loadEntries]);

  useEffect(() => {
    return () => {
      if (pollRef.current !== null) window.clearInterval(pollRef.current);
    };
  }, []);

  const ensurePreview = async (path: string) => {
    if (mediaCache[path]) return;
    try {
      const url = await CompassApi.readMediaBase64(path);
      setMediaCache((prev) => ({ ...prev, [path]: url }));
    } catch {
      // ignore missing file
    }
  };

  const handleCreateNotebook = async () => {
    if (!nbTitle.trim()) return;
    try {
      const created = await CompassApi.upsertNotebook({
        title: nbTitle.trim(),
        description: nbDesc.trim(),
      });
      setNbTitle("");
      setNbDesc("");
      setShowNewNb(false);
      await loadNotebooks();
      setActiveNbId(created.id);
      onToast(`دفترچه «${created.title}» ساخته شد.`);
    } catch (e) {
      onToast(`خطا در ساخت دفترچه: ${String(e)}`);
    }
  };

  const handlePickImage = async (e: React.ChangeEvent<HTMLInputElement>) => {
    const file = e.target.files?.[0];
    if (!file) return;
    try {
      const b64 = await fileToBase64(file);
      const saved = await CompassApi.saveMediaBase64({
        kind: "image",
        originalFilename: file.name,
        base64Data: b64,
      });
      setSavedImagePath(saved);
      setSavedImagePreview(b64);
      onToast("تصویر اسکن دست‌نوشته ذخیره شد.");
    } catch (err) {
      onToast(`خطا در ذخیره تصویر: ${String(err)}`);
    }
    e.target.value = "";
  };

  const handleStartLiveVoice = async () => {
    try {
      await CompassApi.startAsrLive();
      setIsRecording(true);
      setLiveTickText("");
      pollRef.current = window.setInterval(async () => {
        try {
          const tick = await CompassApi.pollAsrLive();
          setLiveTickText(tick.full_text);
        } catch {
          // ignore
        }
      }, 450);
    } catch (err) {
      onToast(`خطا در شروع ضبط mab_asr: ${String(err)}`);
    }
  };

  const handleStopLiveVoice = async () => {
    if (pollRef.current !== null) {
      window.clearInterval(pollRef.current);
      pollRef.current = null;
    }
    try {
      const res = await CompassApi.stopAsrLive();
      setSavedAudioPath(res.audio_path);
      setTranscript((prev) =>
        prev.trim() ? `${prev.trim()}\n${res.transcript}` : res.transcript
      );
      setIsRecording(false);
      setLiveTickText("");
      onToast("صوت و متن آفلاین (mab_asr) آماده ذخیره است.");
    } catch (err) {
      setIsRecording(false);
      onToast(`خطا در توقف ضبط: ${String(err)}`);
    }
  };

  const handleSaveEntry = async () => {
    if (!activeNbId) {
      onToast("ابتدا یک دفترچه انتخاب کنید.");
      return;
    }
    if (!entryTitle.trim() && !entryText.trim() && !transcript.trim() && !savedImagePath && !savedAudioPath) {
      onToast("حداقل یک متن، صوت یا تصویر اسکن وارد کنید.");
      return;
    }
    setSaving(true);
    try {
      const entryType =
        savedImagePath && savedAudioPath
          ? "COMPOSITE_SCAN"
          : savedImagePath
          ? "COMPOSITE_SCAN"
          : savedAudioPath
          ? "VOICE"
          : "TEXT";
      await CompassApi.createNotebookEntry({
        notebookId: activeNbId,
        entryType,
        title: entryTitle.trim() || (entryType === "COMPOSITE_SCAN" ? "اسکن دست‌نوشته + ویس" : "یادداشت"),
        textContent: entryText.trim(),
        transcriptText: transcript.trim(),
        imagePath: savedImagePath,
        audioPath: savedAudioPath,
      });
      setEntryTitle("");
      setEntryText("");
      setTranscript("");
      setSavedImagePath(null);
      setSavedImagePreview(null);
      setSavedAudioPath(null);
      await loadEntries(activeNbId);
      await loadNotebooks();
      onToast("به‌صورت کاملاً آفلاین در دفترچه ذخیره شد (بدون اجرای خودکار AI).");
    } catch (err) {
      onToast(`خطا در ذخیره یادداشت: ${String(err)}`);
    } finally {
      setSaving(false);
    }
  };

  const handleQueueEntry = async (entryId: string) => {
    try {
      const updated = await CompassApi.queueNotebookEntryForAi(entryId);
      onDashboardUpdate(updated);
      if (activeNbId) await loadEntries(activeNbId);
      onToast("در صف دستی هوش مصنوعی قرار گرفت. برای اجرا دکمه «شروع ارسال صف هوش مصنوعی» را بزنید.");
    } catch (err) {
      onToast(`خطا در افزودن به صف: ${String(err)}`);
    }
  };

  const activeNb = notebooks.find((n) => n.id === activeNbId) ?? null;

  return (
    <div className="h-full flex flex-col gap-3 p-3 text-right overflow-y-auto" dir="rtl">
      <div className="flex items-center justify-between gap-2 flex-wrap">
        <div className="flex items-center gap-2">
          <BookOpen className="w-5 h-5 text-indigo-400" />
          <h2 className="text-[14px] font-bold text-white">دفترچه‌ها و انبار دانش محلی</h2>
          <span className="px-2 py-0.5 rounded-full bg-emerald-500/15 border border-emerald-400/30 text-emerald-200 text-[10px]">
            آفلاین • بدون AI خودکار
          </span>
        </div>
        <button
          type="button"
          onClick={() => setShowNewNb((v) => !v)}
          className="px-2.5 py-1 rounded-lg bg-indigo-600 hover:bg-indigo-500 text-white text-[11px] font-semibold flex items-center gap-1"
        >
          <Plus className="w-3.5 h-3.5" />
          <span>دفترچه جدید</span>
        </button>
      </div>

      {asrStatus && (
        <div className="px-3 py-1.5 rounded-xl bg-white/[0.03] border border-white/[0.08] text-[10.5px] text-white/70 flex items-center justify-between gap-2">
          <span>موتور بومی STT: <strong className={asrStatus.ready ? "text-emerald-300" : "text-amber-300"}>{asrStatus.ready ? "آماده (tinyasr Rust)" : "مدل یافت نشد"}</strong></span>
          <span className="font-mono text-[9.5px] text-white/45 truncate">{asrStatus.active_asr_model || asrStatus.models_dir}</span>
        </div>
      )}

      {showNewNb && (
        <div className="rounded-xl border border-indigo-400/30 bg-indigo-500/[0.08] p-3 flex flex-col gap-2">
          <input
            value={nbTitle}
            onChange={(e) => setNbTitle(e.target.value)}
            placeholder="نام دفترچه (مثلاً گردالو، زیگهوش، پژوهش)..."
            className="w-full rounded-lg bg-black/30 border border-white/10 px-2.5 py-1.5 text-[12px] text-white outline-none"
          />
          <input
            value={nbDesc}
            onChange={(e) => setNbDesc(e.target.value)}
            placeholder="توضیح کوتاه (اختیاری)"
            className="w-full rounded-lg bg-black/30 border border-white/10 px-2.5 py-1.5 text-[11.5px] text-white outline-none"
          />
          <div className="flex justify-end gap-2">
            <button type="button" onClick={() => setShowNewNb(false)} className="px-2.5 py-1 text-[11px] text-white/60">انصراف</button>
            <button type="button" onClick={handleCreateNotebook} className="px-3 py-1 rounded-lg bg-indigo-600 text-white text-[11px] font-semibold">ساخت دفترچه</button>
          </div>
        </div>
      )}

      {/* Notebooks strip */}
      <div className="flex items-center gap-2 overflow-x-auto pb-1">
        {loading ? (
          <Loader2 className="w-4 h-4 animate-spin text-white/50" />
        ) : (
          notebooks.map((nb) => (
            <button
              key={nb.id}
              type="button"
              onClick={() => setActiveNbId(nb.id)}
              className={`shrink-0 px-3 py-2 rounded-xl border text-right transition ${
                nb.id === activeNbId
                  ? "bg-indigo-500/20 border-indigo-400/50 text-white"
                  : "bg-white/[0.03] border-white/[0.08] text-white/70 hover:bg-white/[0.07]"
              }`}
            >
              <div className="text-[12px] font-bold flex items-center gap-1.5">
                <span className="w-2 h-2 rounded-full" style={{ backgroundColor: nb.color_hex }} />
                <span>{nb.title}</span>
                <span className="text-[10px] text-white/45 font-mono">({nb.entry_count})</span>
              </div>
              {nb.description && (
                <div className="text-[10px] text-white/45 max-w-[180px] truncate mt-0.5">{nb.description}</div>
              )}
            </button>
          ))
        )}
      </div>

      {/* Composite Entry Composer (Scan Image + Read-Aloud Audio + Transcript) */}
      {activeNb && (
        <div className="rounded-2xl border border-white/[0.09] bg-[#151722] p-3 space-y-2.5">
          <div className="flex items-center justify-between gap-2">
            <span className="text-[12px] font-bold text-indigo-200">
              ثبت جدید در «{activeNb.title}» (متن / ویس / اسکن دست‌نوشته + روخوانی)
            </span>
          </div>

          <input
            value={entryTitle}
            onChange={(e) => setEntryTitle(e.target.value)}
            placeholder="عنوان یادداشت یا دست‌نوشته..."
            className="w-full rounded-lg bg-black/30 border border-white/10 px-2.5 py-1.5 text-[12px] text-white outline-none"
          />
          <textarea
            value={entryText}
            onChange={(e) => setEntryText(e.target.value)}
            rows={2}
            placeholder="یادداشت متنی یا نکته تکمیلی..."
            className="w-full rounded-lg bg-black/30 border border-white/10 px-2.5 py-1.5 text-[11.5px] text-white outline-none resize-y"
          />

          <div className="flex items-center gap-2 flex-wrap">
            <label className="cursor-pointer px-2.5 py-1.5 rounded-lg bg-white/[0.06] hover:bg-white/[0.12] border border-white/10 text-[11px] text-white/85 flex items-center gap-1.5">
              <Upload className="w-3.5 h-3.5 text-cyan-300" />
              <span>{savedImagePath ? "تغییر تصویر اسکن" : "افزودن اسکن دست‌نوشته"}</span>
              <input type="file" accept="image/*" className="hidden" onChange={handlePickImage} />
            </label>

            {!isRecording ? (
              <button
                type="button"
                onClick={handleStartLiveVoice}
                className="px-2.5 py-1.5 rounded-lg bg-rose-500/20 hover:bg-rose-500/30 border border-rose-400/35 text-rose-100 text-[11px] font-semibold flex items-center gap-1.5"
              >
                <Mic className="w-3.5 h-3.5" />
                <span>ضبط ویس / روخوانی (mab_asr)</span>
              </button>
            ) : (
              <button
                type="button"
                onClick={handleStopLiveVoice}
                className="px-2.5 py-1.5 rounded-lg bg-rose-600 text-white text-[11px] font-bold flex items-center gap-1.5 animate-pulse"
              >
                <Square className="w-3 h-3" />
                <span>توقف و تبدیل آفلاین</span>
              </button>
            )}

            <button
              type="button"
              disabled={saving || isRecording}
              onClick={handleSaveEntry}
              className="mr-auto px-3 py-1.5 rounded-lg bg-emerald-600 hover:bg-emerald-500 text-white text-[11px] font-bold flex items-center gap-1.5 disabled:opacity-40"
            >
              {saving ? <Loader2 className="w-3.5 h-3.5 animate-spin" /> : <Plus className="w-3.5 h-3.5" />}
              <span>ذخیره آفلاین</span>
            </button>
          </div>

          {isRecording && liveTickText && (
            <div className="rounded-lg bg-rose-950/30 border border-rose-500/30 px-2.5 py-1.5 text-[11px] text-rose-100">
              {liveTickText}
            </div>
          )}

          {savedImagePreview && (
            <div className="flex items-center gap-2">
              <img src={savedImagePreview} alt="preview" className="h-16 rounded-lg border border-white/15 object-cover" />
              <span className="text-[10.5px] text-cyan-200">تصویر اسکن پیوست شد.</span>
            </div>
          )}

          {(transcript || savedAudioPath) && (
            <textarea
              value={transcript}
              onChange={(e) => setTranscript(e.target.value)}
              rows={2}
              placeholder="متن تبدیل‌شده از صوت (قابل ویرایش)..."
              className="w-full rounded-lg bg-emerald-950/20 border border-emerald-500/30 px-2.5 py-1.5 text-[11.5px] text-emerald-100 outline-none"
            />
          )}
        </div>
      )}

      {/* Entries list */}
      <div className="space-y-2">
        {entries.length === 0 ? (
          <div className="text-center py-8 text-[12px] text-white/40">
            هنوز یادداشتی در این دفترچه ثبت نشده است.
          </div>
        ) : (
          entries.map((ent) => (
            <div key={ent.id} className="rounded-xl border border-white/[0.08] bg-white/[0.025] p-3 space-y-2">
              <div className="flex items-start justify-between gap-2">
                <div className="space-y-0.5">
                  <div className="flex items-center gap-1.5 flex-wrap">
                    <span className="px-1.5 py-0.5 rounded bg-indigo-500/20 text-indigo-200 text-[9.5px] font-semibold">
                      {ent.entry_type === "COMPOSITE_SCAN" ? "اسکن + ویس" : ent.entry_type === "VOICE" ? "ویس" : "متن"}
                    </span>
                    <span className={`px-1.5 py-0.5 rounded text-[9.5px] ${
                      ent.ai_status === "QUEUED" ? "bg-amber-500/20 text-amber-200" :
                      ent.ai_status === "PROCESSED" ? "bg-emerald-500/20 text-emerald-200" :
                      "bg-white/10 text-white/60"
                    }`}>
                      {ent.ai_status === "LOCAL_ONLY" ? "آفلاین" : ent.ai_status}
                    </span>
                    <span className="text-[12.5px] font-bold text-white">{ent.title || "بدون عنوان"}</span>
                  </div>
                  <div className="text-[10px] text-white/40 font-mono">{ent.created_at.slice(0, 16).replace("T", " ")}</div>
                </div>
                <div className="flex items-center gap-1">
                  {ent.ai_status === "LOCAL_ONLY" && (
                    <button
                      type="button"
                      onClick={() => handleQueueEntry(ent.id)}
                      className="px-2 py-1 rounded-lg bg-blue-600/80 hover:bg-blue-500 text-white text-[10px] flex items-center gap-1"
                    >
                      <Send className="w-3 h-3" />
                      <span>ارسال به صف AI</span>
                    </button>
                  )}
                  <button
                    type="button"
                    onClick={async () => {
                      await CompassApi.deleteNotebookEntry(ent.id);
                      if (activeNbId) await loadEntries(activeNbId);
                      await loadNotebooks();
                    }}
                    className="p-1 rounded hover:bg-rose-500/20 text-white/45 hover:text-rose-300"
                  >
                    <Trash2 className="w-3.5 h-3.5" />
                  </button>
                </div>
              </div>

              {ent.text_content && (
                <p className="text-[11.5px] text-white/85 whitespace-pre-wrap">{ent.text_content}</p>
              )}
              {ent.transcript_text && (
                <div className="rounded-lg bg-emerald-500/[0.07] border border-emerald-400/20 px-2.5 py-1.5 text-[11px] text-emerald-100 whitespace-pre-wrap">
                  <div className="text-[9.5px] text-emerald-300/80 mb-0.5">متن روخوانی/ویس:</div>
                  {ent.transcript_text}
                </div>
              )}

              <div className="flex items-center gap-2 flex-wrap">
                {ent.image_path && (
                  mediaCache[ent.image_path] ? (
                    <img src={mediaCache[ent.image_path]} alt="scan" className="h-24 rounded-lg border border-white/15 object-cover" />
                  ) : (
                    <button
                      type="button"
                      onClick={() => ensurePreview(ent.image_path!)}
                      className="px-2 py-1 rounded bg-white/[0.06] text-[10.5px] text-cyan-200 flex items-center gap-1"
                    >
                      <ImageIcon className="w-3 h-3" />
                      <span>نمایش تصویر اسکن</span>
                    </button>
                  )
                )}
                {ent.audio_path && (
                  mediaCache[ent.audio_path] ? (
                    <audio controls src={mediaCache[ent.audio_path]} className="h-8 max-w-[260px]" />
                  ) : (
                    <button
                      type="button"
                      onClick={() => ensurePreview(ent.audio_path!)}
                      className="px-2 py-1 rounded bg-white/[0.06] text-[10.5px] text-emerald-200 flex items-center gap-1"
                    >
                      <Volume2 className="w-3 h-3" />
                      <span>پخش ویس روخوانی</span>
                    </button>
                  )
                )}
              </div>
            </div>
          ))
        )}
      </div>
    </div>
  );
}
