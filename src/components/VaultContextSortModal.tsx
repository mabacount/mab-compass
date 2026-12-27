import { useCallback, useEffect, useRef, useState } from "react";
import {
  CheckCircle2,
  FolderArchive,
  Loader2,
  Mic,
  Play,
  Square,
  X,
} from "lucide-react";
import {
  CompassApi,
  Notebook,
  VaultSortPackage,
} from "../lib/tauri_api";

interface VaultContextSortViewProps {
  initialPaths?: string[];
  onClose?: () => void;
  onToast: (msg: string) => void;
  isModal?: boolean;
}

export function VaultContextSortView({
  initialPaths = [],
  onClose,
  onToast,
  isModal = false,
}: VaultContextSortViewProps) {
  const [pathsText, setPathsText] = useState(initialPaths.join("\n"));
  const [archiveRoot, setArchiveRoot] = useState("");
  const [notebooks, setNotebooks] = useState<Notebook[]>([]);
  const [notebookId, setNotebookId] = useState("");
  const [userNote, setUserNote] = useState("");
  const [transcript, setTranscript] = useState("");
  const [audioPath, setAudioPath] = useState<string | null>(null);
  const [isRecording, setIsRecording] = useState(false);
  const [livePreview, setLivePreview] = useState("");
  const [packages, setPackages] = useState<VaultSortPackage[]>([]);
  const [busy, setBusy] = useState(false);
  const pollRef = useRef<number | null>(null);

  const refresh = useCallback(async () => {
    try {
      const [pkgs, nbs] = await Promise.all([
        CompassApi.listVaultSortPackages(),
        CompassApi.listNotebooks(),
      ]);
      setPackages(pkgs);
      setNotebooks(nbs);
      if (nbs.length > 0 && !notebookId) setNotebookId(nbs[0].id);
    } catch {
      // ignore
    }
    CompassApi.getDefaultVaultArchiveRoot()
      .then(setArchiveRoot)
      .catch(() => {});
  }, [notebookId]);

  useEffect(() => {
    void refresh();
    return () => {
      if (pollRef.current !== null) window.clearInterval(pollRef.current);
    };
  }, [refresh]);

  useEffect(() => {
    if (initialPaths.length > 0) setPathsText(initialPaths.join("\n"));
  }, [initialPaths]);

  const startRec = async () => {
    try {
      await CompassApi.startAsrLive();
      setIsRecording(true);
      setLivePreview("");
      pollRef.current = window.setInterval(async () => {
        try {
          const tick = await CompassApi.pollAsrLive();
          setLivePreview(tick.full_text);
        } catch {
          // ignore
        }
      }, 450);
    } catch (e) {
      onToast(`خطا در ضبط ویس توضیحی: ${String(e)}`);
    }
  };

  const stopRec = async () => {
    if (pollRef.current !== null) {
      window.clearInterval(pollRef.current);
      pollRef.current = null;
    }
    try {
      const res = await CompassApi.stopAsrLive();
      setAudioPath(res.audio_path);
      setTranscript((prev) => (prev.trim() ? `${prev.trim()}\n${res.transcript}` : res.transcript));
      setIsRecording(false);
      setLivePreview("");
    } catch (e) {
      setIsRecording(false);
      onToast(`خطا در توقف ضبط: ${String(e)}`);
    }
  };

  const handleSaveAndOptionallySort = async (executeNow: boolean) => {
    const filePaths = pathsText
      .split(/\r?\n/)
      .map((s) => s.trim())
      .filter(Boolean);
    if (filePaths.length === 0) {
      onToast("حداقل یک مسیر فایل وارد کنید.");
      return;
    }
    setBusy(true);
    try {
      const pkg = await CompassApi.createVaultSortPackage({
        filePaths,
        audioPath,
        transcriptText: transcript.trim(),
        userNote: userNote.trim(),
        notebookId: notebookId || null,
      });

      if (executeNow) {
        const res = await CompassApi.executeVaultSortPackage({
          packageId: pkg.id,
          customArchiveRoot: archiveRoot.trim() || null,
        });
        onToast(
          `آرشیو انجام شد: ${res.moved_count} فایل منتقل شد (${res.parked_duplicates} تکراری) و فایل راهنمای .md ساخته شد.`
        );
      } else {
        onToast("بسته مرتب‌سازی (مسیرها + صوت + متن) در صف ذخیره شد.");
      }

      setPathsText("");
      setTranscript("");
      setUserNote("");
      setAudioPath(null);
      await refresh();
    } catch (e) {
      onToast(`خطا در مرتب‌سازی Mab-Vault: ${String(e)}`);
    } finally {
      setBusy(false);
    }
  };

  const inner = (
    <div className="flex flex-col gap-3 p-3.5 text-right overflow-y-auto h-full" dir="rtl">
      <div className="flex items-center justify-between gap-2">
        <div className="flex items-center gap-2">
          <FolderArchive className="w-5 h-5 text-amber-400" />
          <h2 className="text-[14px] font-bold text-white">مرتب‌سازی Mab-Vault (کلیک‌راست ویندوز + ویس)</h2>
        </div>
        {isModal && onClose && (
          <button type="button" onClick={onClose} className="p-1.5 rounded-lg hover:bg-white/10 text-white/60">
            <X className="w-4 h-4" />
          </button>
        )}
      </div>

      <div className="rounded-xl border border-amber-400/25 bg-amber-500/[0.06] px-3 py-2 text-[10.5px] text-amber-100/90 space-y-0.5">
        <div>پوشه آرشیو مقصد: <span className="font-mono" dir="ltr">{archiveRoot || "Mab_Archive"}</span></div>
        <div className="text-white/55">
          باگ‌های قدیمی <span className="font-mono">filename/input_filename</span> و لود دوگانه VRAM برطرف شده‌اند.
        </div>
      </div>

      <div className="rounded-2xl border border-white/[0.09] bg-[#151722] p-3 space-y-2.5">
        <label className="text-[11px] font-semibold text-white/80 block">
          مسیر کامل فایل‌های انتخاب‌شده (هر فایل در یک خط):
        </label>
        <textarea
          value={pathsText}
          onChange={(e) => setPathsText(e.target.value)}
          rows={3}
          dir="ltr"
          placeholder="D:\Downloads\contract.pdf"
          className="w-full rounded-lg bg-black/35 border border-white/10 px-2.5 py-1.5 text-[11px] font-mono text-white/90 outline-none"
        />

        <div className="flex items-center gap-2 flex-wrap">
          {!isRecording ? (
            <button
              type="button"
              onClick={startRec}
              className="px-3 py-1.5 rounded-lg bg-rose-500/20 hover:bg-rose-500/30 border border-rose-400/35 text-rose-100 text-[11px] font-semibold flex items-center gap-1.5"
            >
              <Mic className="w-3.5 h-3.5" />
              <span>ضبط ویس توضیحی</span>
            </button>
          ) : (
            <button
              type="button"
              onClick={stopRec}
              className="px-3 py-1.5 rounded-lg bg-rose-600 text-white text-[11px] font-bold flex items-center gap-1.5 animate-pulse"
            >
              <Square className="w-3 h-3" />
              <span>توقف و تبدیل آفلاین</span>
            </button>
          )}

          <select
            value={notebookId}
            onChange={(e) => setNotebookId(e.target.value)}
            className="rounded-lg bg-black/35 border border-white/10 px-2.5 py-1.5 text-[11px] text-white outline-none"
          >
            <option value="">بدون لینک به دفترچه</option>
            {notebooks.map((nb) => (
              <option key={nb.id} value={nb.id}>لینک به دفترچه: {nb.title}</option>
            ))}
          </select>
        </div>

        {isRecording && livePreview && (
          <div className="rounded-lg bg-rose-950/35 border border-rose-400/30 px-2.5 py-1.5 text-[11px] text-rose-100">
            {livePreview}
          </div>
        )}

        <textarea
          value={transcript}
          onChange={(e) => setTranscript(e.target.value)}
          rows={2}
          placeholder="متن ویس توضیحی (این فایل‌ها چیستند و مربوط به کدام پروژه‌اند؟)..."
          className="w-full rounded-lg bg-emerald-950/20 border border-emerald-500/30 px-2.5 py-1.5 text-[11.5px] text-emerald-100 outline-none"
        />

        <input
          value={userNote}
          onChange={(e) => setUserNote(e.target.value)}
          placeholder="یادداشت تکمیلی اختیاری..."
          className="w-full rounded-lg bg-black/30 border border-white/10 px-2.5 py-1.5 text-[11.5px] text-white outline-none"
        />

        <div className="flex items-center justify-end gap-2 pt-1">
          <button
            type="button"
            disabled={busy || isRecording}
            onClick={() => handleSaveAndOptionallySort(false)}
            className="px-3 py-1.5 rounded-lg bg-white/[0.08] hover:bg-white/[0.14] text-white text-[11px] font-semibold disabled:opacity-40"
          >
            ذخیره بسته در صف
          </button>
          <button
            type="button"
            disabled={busy || isRecording}
            onClick={() => handleSaveAndOptionallySort(true)}
            className="px-3.5 py-1.5 rounded-lg bg-amber-600 hover:bg-amber-500 text-white text-[11.5px] font-bold flex items-center gap-1.5 disabled:opacity-40"
          >
            {busy ? <Loader2 className="w-3.5 h-3.5 animate-spin" /> : <Play className="w-3.5 h-3.5" />}
            <span>مرتب‌سازی آفلاین و تولید .md</span>
          </button>
        </div>
      </div>

      {/* History */}
      <div className="space-y-2">
        <div className="text-[11.5px] font-bold text-white/75">بسته‌های اخیر Mab-Vault ({packages.length})</div>
        {packages.map((pkg) => (
          <div key={pkg.id} className="rounded-xl border border-white/[0.08] bg-white/[0.025] p-2.5 space-y-1 text-[11px]">
            <div className="flex items-center justify-between gap-2">
              <div className="flex items-center gap-1.5">
                <span className="font-mono text-[10px] text-amber-300">{pkg.id}</span>
                <span className={`px-1.5 py-0.5 rounded text-[9.5px] ${
                  pkg.status === "SORTED" ? "bg-emerald-500/20 text-emerald-200" : "bg-white/10 text-white/65"
                }`}>
                  {pkg.status === "SORTED" ? "آرشیو شده" : "در صف"}
                </span>
                <span className="text-white/50">{pkg.file_paths.length} فایل</span>
              </div>
              {pkg.status !== "SORTED" && (
                <button
                  type="button"
                  onClick={async () => {
                    const res = await CompassApi.executeVaultSortPackage({
                      packageId: pkg.id,
                      customArchiveRoot: archiveRoot.trim() || null,
                    });
                    onToast(`آرشیو شد: ${res.moved_count} فایل.`);
                    await refresh();
                  }}
                  className="px-2 py-0.5 rounded bg-amber-600 text-white text-[10px]"
                >
                  اجرا
                </button>
              )}
            </div>
            {pkg.transcript_text && <div className="text-white/80">{pkg.transcript_text}</div>}
            {pkg.index_md_path && (
              <div className="text-[10px] text-emerald-300 font-mono flex items-center gap-1" dir="ltr">
                <CheckCircle2 className="w-3 h-3 shrink-0" />
                <span className="truncate">{pkg.index_md_path}</span>
              </div>
            )}
          </div>
        ))}
      </div>
    </div>
  );

  if (isModal) {
    return (
      <div className="fixed inset-0 z-50 bg-black/70 backdrop-blur-sm flex items-center justify-center p-4">
        <div className="w-full max-w-2xl max-h-[88vh] rounded-2xl border border-amber-400/35 bg-[#12141f] shadow-2xl overflow-hidden flex flex-col">
          {inner}
        </div>
      </div>
    );
  }
  return inner;
}
