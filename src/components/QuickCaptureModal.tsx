import { useEffect, useRef, useState } from "react";
import {
  Loader2,
  Mic,
  Save,
  Square,
  Upload,
  X,
} from "lucide-react";
import { CompassApi, Notebook } from "../lib/tauri_api";

interface QuickCaptureModalProps {
  open: boolean;
  onClose: () => void;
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

export function QuickCaptureModal({ open, onClose, onToast }: QuickCaptureModalProps) {
  const [notebooks, setNotebooks] = useState<Notebook[]>([]);
  const [targetNbId, setTargetNbId] = useState<string>("");
  const [title, setTitle] = useState("");
  const [noteText, setNoteText] = useState("");
  const [transcript, setTranscript] = useState("");
  const [audioPath, setAudioPath] = useState<string | null>(null);
  const [imagePath, setImagePath] = useState<string | null>(null);
  const [imagePreview, setImagePreview] = useState<string | null>(null);
  const [isRecording, setIsRecording] = useState(false);
  const [livePreview, setLivePreview] = useState("");
  const [saving, setSaving] = useState(false);
  const pollRef = useRef<number | null>(null);

  useEffect(() => {
    if (!open) return;
    CompassApi.listNotebooks()
      .then((list) => {
        setNotebooks(list);
        if (list.length > 0 && !targetNbId) setTargetNbId(list[0].id);
      })
      .catch(() => {});
    return () => {
      if (pollRef.current !== null) window.clearInterval(pollRef.current);
    };
  }, [open, targetNbId]);

  if (!open) return null;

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
      onToast(`خطا در شروع ضبط آفلاین: ${String(e)}`);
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

  const pickImage = async (e: React.ChangeEvent<HTMLInputElement>) => {
    const file = e.target.files?.[0];
    if (!file) return;
    try {
      const b64 = await fileToBase64(file);
      const saved = await CompassApi.saveMediaBase64({
        kind: "image",
        originalFilename: file.name,
        base64Data: b64,
      });
      setImagePath(saved);
      setImagePreview(b64);
    } catch (err) {
      onToast(`خطا در ذخیره تصویر: ${String(err)}`);
    }
    e.target.value = "";
  };

  const handleSaveOffline = async () => {
    const nbId = targetNbId || notebooks[0]?.id;
    if (!nbId) {
      onToast("دفترچه‌ای برای ذخیره یافت نشد.");
      return;
    }
    if (!noteText.trim() && !transcript.trim() && !imagePath && !audioPath) {
      onToast("متن، ویس یا اسکن دست‌نوشته وارد کنید.");
      return;
    }
    setSaving(true);
    try {
      const entryType = imagePath ? "COMPOSITE_SCAN" : audioPath ? "VOICE" : "TEXT";
      await CompassApi.createNotebookEntry({
        notebookId: nbId,
        entryType,
        title: title.trim() || "ثبت سریع («هی بنده»)",
        textContent: noteText.trim(),
        transcriptText: transcript.trim(),
        imagePath,
        audioPath,
      });
      setTitle("");
      setNoteText("");
      setTranscript("");
      setAudioPath(null);
      setImagePath(null);
      setImagePreview(null);
      onToast("ثبت سریع به‌صورت کاملاً آفلاین ذخیره شد (بدون اجرای AI).");
      onClose();
    } catch (err) {
      onToast(`خطا در ذخیره: ${String(err)}`);
    } finally {
      setSaving(false);
    }
  };

  return (
    <div className="fixed inset-0 z-50 bg-black/70 backdrop-blur-sm flex items-center justify-center p-4" dir="rtl">
      <div className="w-full max-w-lg rounded-2xl border border-indigo-400/35 bg-[#12141f] shadow-2xl overflow-hidden">
        <div className="px-4 py-3 border-b border-white/[0.08] flex items-center justify-between">
          <div>
            <div className="text-[13.5px] font-bold text-white flex items-center gap-2">
              <Mic className="w-4 h-4 text-rose-400" />
              <span>ثبت سریع «هی بنده» (آفلاین و بدون AI)</span>
            </div>
            <div className="text-[10px] text-white/45 mt-0.5">
              کلید میانبر: <span className="font-mono">Ctrl + Shift + Space</span>
            </div>
          </div>
          <button type="button" onClick={onClose} className="p-1.5 rounded-lg hover:bg-white/10 text-white/60">
            <X className="w-4 h-4" />
          </button>
        </div>

        <div className="p-4 space-y-3">
          <div className="flex items-center gap-2">
            <label className="text-[11px] text-white/65 shrink-0">مقصد:</label>
            <select
              value={targetNbId}
              onChange={(e) => setTargetNbId(e.target.value)}
              className="flex-1 rounded-lg bg-black/35 border border-white/10 px-2.5 py-1.5 text-[11.5px] text-white outline-none"
            >
              {notebooks.map((nb) => (
                <option key={nb.id} value={nb.id}>{nb.title}</option>
              ))}
            </select>
          </div>

          <input
            value={title}
            onChange={(e) => setTitle(e.target.value)}
            placeholder="عنوان کوتاه (اختیاری)"
            className="w-full rounded-lg bg-black/30 border border-white/10 px-2.5 py-1.5 text-[12px] text-white outline-none"
          />

          <div className="flex items-center gap-2 flex-wrap">
            {!isRecording ? (
              <button
                type="button"
                onClick={startRec}
                className="px-3 py-2 rounded-xl bg-rose-500/20 hover:bg-rose-500/30 border border-rose-400/40 text-rose-100 text-[11.5px] font-bold flex items-center gap-1.5"
              >
                <Mic className="w-4 h-4" />
                <span>شروع ضبط صدا (mab_asr)</span>
              </button>
            ) : (
              <button
                type="button"
                onClick={stopRec}
                className="px-3 py-2 rounded-xl bg-rose-600 text-white text-[11.5px] font-bold flex items-center gap-1.5 animate-pulse"
              >
                <Square className="w-3.5 h-3.5" />
                <span>توقف ضبط</span>
              </button>
            )}

            <label className="cursor-pointer px-3 py-2 rounded-xl bg-white/[0.06] hover:bg-white/[0.12] border border-white/10 text-[11.5px] text-white/85 flex items-center gap-1.5">
              <Upload className="w-3.5 h-3.5 text-cyan-300" />
              <span>{imagePath ? "تصویر پیوست شد" : "اسکن دست‌نوشته"}</span>
              <input type="file" accept="image/*" className="hidden" onChange={pickImage} />
            </label>
          </div>

          {isRecording && livePreview && (
            <div className="rounded-lg bg-rose-950/35 border border-rose-400/30 p-2 text-[11.5px] text-rose-100">
              {livePreview}
            </div>
          )}

          {imagePreview && (
            <img src={imagePreview} alt="scan" className="h-20 rounded-lg border border-white/15 object-cover" />
          )}

          <textarea
            value={transcript}
            onChange={(e) => setTranscript(e.target.value)}
            rows={2}
            placeholder="متن تبدیل‌شده از صوت..."
            className="w-full rounded-lg bg-emerald-950/20 border border-emerald-500/30 px-2.5 py-1.5 text-[11.5px] text-emerald-100 outline-none"
          />

          <textarea
            value={noteText}
            onChange={(e) => setNoteText(e.target.value)}
            rows={2}
            placeholder="یادداشت متنی فوری..."
            className="w-full rounded-lg bg-black/30 border border-white/10 px-2.5 py-1.5 text-[11.5px] text-white outline-none"
          />

          <div className="flex items-center justify-end gap-2 pt-1">
            <button type="button" onClick={onClose} className="px-3 py-1.5 text-[11.5px] text-white/60">
              بستن
            </button>
            <button
              type="button"
              disabled={saving || isRecording}
              onClick={handleSaveOffline}
              className="px-4 py-1.5 rounded-xl bg-emerald-600 hover:bg-emerald-500 text-white text-[12px] font-bold flex items-center gap-1.5 disabled:opacity-40"
            >
              {saving ? <Loader2 className="w-4 h-4 animate-spin" /> : <Save className="w-4 h-4" />}
              <span>ذخیره آفلاین</span>
            </button>
          </div>
        </div>
      </div>
    </div>
  );
}
