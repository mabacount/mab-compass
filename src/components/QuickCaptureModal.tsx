import { useEffect, useRef, useState } from "react";
import {
  Check,
  ClipboardCopy,
  Ear,
  Inbox,
  Loader2,
  Mic,
  Square,
  X,
} from "lucide-react";
import { CompassApi } from "../lib/tauri_api";

interface QuickCaptureModalProps {
  open: boolean;
  autoStartRecording?: boolean;
  onClose: () => void;
  onToast: (msg: string) => void;
}

/**
 * Ultra-minimal Voxa-style floating popup («هی بنده»).
 * Zero clutter: NO project picker, NO title field, NO extra forms.
 * Every voice note goes straight to the Unified Inbox (NB-INBOX) so manual AI processing
 * can later split multiple points across projects.
 */
export function QuickCaptureModal({
  open,
  autoStartRecording = false,
  onClose,
  onToast,
}: QuickCaptureModalProps) {
  const [transcript, setTranscript] = useState("");
  const [audioPath, setAudioPath] = useState<string | null>(null);
  const [isRecording, setIsRecording] = useState(false);
  const [livePreview, setLivePreview] = useState("");
  const [saving, setSaving] = useState(false);
  const [copiedFlag, setCopiedFlag] = useState(false);
  const [wakeActive, setWakeActive] = useState(false);
  const pollRef = useRef<number | null>(null);
  const startedRef = useRef(false);

  const stopPolling = () => {
    if (pollRef.current !== null) {
      window.clearInterval(pollRef.current);
      pollRef.current = null;
    }
  };

  const startRec = async () => {
    try {
      await CompassApi.startAsrLive();
      setIsRecording(true);
      setLivePreview("");
      stopPolling();
      pollRef.current = window.setInterval(async () => {
        try {
          const tick = await CompassApi.pollAsrLive();
          setLivePreview(tick.full_text);
        } catch {
          // ignore
        }
      }, 320);
    } catch (e) {
      onToast(`خطا در شروع ضبط: ${String(e)}`);
    }
  };

  const stopRec = async (): Promise<{ text: string; path: string | null }> => {
    stopPolling();
    try {
      const res = await CompassApi.stopAsrLive();
      setAudioPath(res.audio_path);
      const merged = transcript.trim()
        ? `${transcript.trim()} ${res.transcript}`.trim()
        : res.transcript;
      setTranscript(merged);
      setIsRecording(false);
      setLivePreview("");
      return { text: merged, path: res.audio_path };
    } catch (e) {
      setIsRecording(false);
      onToast(`خطا در توقف ضبط: ${String(e)}`);
      return { text: transcript, path: audioPath };
    }
  };

  useEffect(() => {
    if (!open) {
      startedRef.current = false;
      stopPolling();
      return;
    }
    CompassApi.getWakeStatus().then(setWakeActive).catch(() => {});
    if (autoStartRecording && !startedRef.current && !isRecording) {
      startedRef.current = true;
      void startRec();
    }
    return () => stopPolling();
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, [open, autoStartRecording]);

  if (!open) return null;

  const displayText = isRecording
    ? [transcript.trim(), livePreview.trim()].filter(Boolean).join(" ")
    : transcript;

  const handleSaveToInbox = async (andPasteToActive: boolean) => {
    setSaving(true);
    try {
      let finalText = transcript.trim();
      let finalPath = audioPath;
      if (isRecording) {
        const stopped = await stopRec();
        finalText = stopped.text.trim();
        finalPath = stopped.path;
      }
      if (!finalText) {
        onToast("هنوز متنی ضبط نشده است.");
        setSaving(false);
        return;
      }

      // 1. Copy to OS clipboard immediately
      try {
        await navigator.clipboard.writeText(finalText);
        setCopiedFlag(true);
        window.setTimeout(() => setCopiedFlag(false), 1200);
      } catch {
        // ignore clipboard permission edge case
      }

      // 2. Always persist directly to Unified Inbox (NO project prompt!)
      await CompassApi.saveInboxVoiceNote({
        audioPath: finalPath,
        transcriptText: finalText,
      });

      setTranscript("");
      setAudioPath(null);
      setLivePreview("");
      onClose();

      if (andPasteToActive) {
        // Wait briefly so OS focus returns to previous app (e.g., Telegram), then Ctrl+V
        window.setTimeout(() => {
          CompassApi.pasteToActiveWindow().catch(() => {});
        }, 180);
        onToast("در صندوق ورودی ذخیره و در پنجره فعال درج شد.");
      } else {
        onToast("در صندوق ورودی ذخیره و در کلیپ‌بورد کپی شد.");
      }
    } catch (err) {
      onToast(`خطا در ذخیره: ${String(err)}`);
    } finally {
      setSaving(false);
    }
  };

  const handleToggleWake = async () => {
    try {
      if (wakeActive) {
        await CompassApi.stopWakeListener();
        setWakeActive(false);
        onToast("شنود پس‌زمینه «هی بنده» متوقف شد.");
      } else {
        await CompassApi.startWakeListener();
        setWakeActive(true);
        onToast("شنود آفلاین «هی بنده» فعال شد.");
      }
    } catch (err) {
      onToast(`خطا در تغییر شنود «هی بنده»: ${String(err)}`);
    }
  };

  return (
    <div
      className="fixed inset-x-0 bottom-8 z-50 flex justify-center px-4 pointer-events-none"
      dir="rtl"
    >
      <div className="pointer-events-auto w-full max-w-[440px] rounded-[14px] bg-[#161618] border border-white/[0.11] shadow-2xl overflow-hidden">
        {/* Minimal Top Strip */}
        <div className="px-3.5 py-2 border-b border-white/[0.065] flex items-center justify-between gap-2 bg-[#111112]">
          <div className="flex items-center gap-2 min-w-0">
            <span
              className={`w-2 h-2 rounded-full shrink-0 ${
                isRecording ? "bg-rose-500 animate-pulse" : "bg-white/35"
              }`}
            />
            <span className="text-[12px] font-medium text-[#E4E4E7] truncate">
              {isRecording ? "در حال گوش دادن..." : "هی بنده"}
            </span>
            <span className="text-[10.5px] text-[#63636B] font-mono hidden sm:inline">
              → صندوق ورودی
            </span>
          </div>

          <div className="flex items-center gap-1">
            <button
              type="button"
              onClick={handleToggleWake}
              title={wakeActive ? "توقف شنود «هی بنده»" : "فعال‌سازی شنود پس‌زمینه «هی بنده»"}
              className={`h-6 px-2 rounded-[6px] text-[10.5px] flex items-center gap-1 transition ${
                wakeActive
                  ? "bg-[#242427] text-[#E4E4E7] border border-white/[0.12]"
                  : "text-[#63636B] hover:text-[#E4E4E7] hover:bg-[#1E1E20]"
              }`}
            >
              <Ear className="w-3 h-3" strokeWidth={1.6} />
              <span>{wakeActive ? "شنود فعال" : "شنود"}</span>
            </button>

            <button
              type="button"
              onClick={onClose}
              className="w-6 h-6 rounded-[6px] flex items-center justify-center text-[#63636B] hover:text-[#E4E4E7] hover:bg-[#1E1E20] transition"
            >
              <X className="w-3.5 h-3.5" strokeWidth={1.6} />
            </button>
          </div>
        </div>

        {/* Live Transcript Body */}
        <div className="p-3 space-y-2.5">
          <textarea
            value={displayText}
            onChange={(e) => {
              if (!isRecording) setTranscript(e.target.value);
            }}
            readOnly={isRecording}
            rows={3}
            placeholder="شروع به صحبت کنید یا روی دکمه میکروفون بزنید..."
            className="w-full rounded-[10px] bg-[#0B0B0C] border border-white/[0.08] focus:border-white/[0.22] px-3 py-2 text-[13.5px] leading-[1.7] text-[#E4E4E7] placeholder:text-[#63636B] outline-none resize-none"
          />

          {/* Compact Action Row: Mic + Copy/Paste + Save to Inbox */}
          <div className="flex items-center justify-between gap-2">
            {!isRecording ? (
              <button
                type="button"
                onClick={startRec}
                className="w-9 h-9 rounded-full bg-[#F4F4F5] hover:bg-white text-[#0B0B0C] flex items-center justify-center transition shrink-0"
                title="شروع ضبط صدا"
              >
                <Mic className="w-4 h-4" strokeWidth={1.8} />
              </button>
            ) : (
              <button
                type="button"
                onClick={() => void stopRec()}
                className="w-9 h-9 rounded-full bg-rose-600 hover:bg-rose-500 text-white flex items-center justify-center transition shrink-0 animate-pulse"
                title="توقف ضبط"
              >
                <Square className="w-3.5 h-3.5" strokeWidth={2} />
              </button>
            )}

            <div className="flex items-center gap-1.5 flex-1 justify-end">
              <button
                type="button"
                disabled={saving || !displayText.trim()}
                onClick={() => void handleSaveToInbox(false)}
                className="h-8 px-2.5 rounded-[8px] bg-[#242427] hover:bg-[#2C2C30] border border-white/[0.09] text-[#E4E4E7] text-[11.5px] font-medium flex items-center gap-1.5 transition disabled:opacity-35"
                title="ذخیره آفلاین در صندوق ورودی و کپی متن"
              >
                {copiedFlag ? (
                  <Check className="w-3.5 h-3.5" strokeWidth={1.8} />
                ) : (
                  <Inbox className="w-3.5 h-3.5 text-white/65" strokeWidth={1.6} />
                )}
                <span>ذخیره در صندوق</span>
              </button>

              <button
                type="button"
                disabled={saving || !displayText.trim()}
                onClick={() => void handleSaveToInbox(true)}
                className="h-8 px-3 rounded-[8px] bg-[#F4F4F5] hover:bg-white text-[#0B0B0C] text-[11.5px] font-semibold flex items-center gap-1.5 transition disabled:opacity-35"
                title="ذخیره در صندوق ورودی + کپی و درج خودکار در فیلد تایپ باز (مثل تلگرام)"
              >
                {saving ? (
                  <Loader2 className="w-3.5 h-3.5 animate-spin" />
                ) : (
                  <ClipboardCopy className="w-3.5 h-3.5" strokeWidth={1.8} />
                )}
                <span>کپی و درج در متن باز</span>
              </button>
            </div>
          </div>
        </div>
      </div>
    </div>
  );
}
