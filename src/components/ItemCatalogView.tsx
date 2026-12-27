import { useCallback, useEffect, useState } from "react";
import {
  Image as ImageIcon,
  Plus,
  Shirt,
  Sparkles,
  Trash2,
  Upload,
} from "lucide-react";
import {
  CatalogItem,
  CompassApi,
  ItemCollection,
} from "../lib/tauri_api";

interface ItemCatalogViewProps {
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

export function ItemCatalogView({ onToast }: ItemCatalogViewProps) {
  const [collections, setCollections] = useState<ItemCollection[]>([]);
  const [activeColId, setActiveColId] = useState<string | null>(null);
  const [items, setItems] = useState<CatalogItem[]>([]);
  const [mediaCache, setMediaCache] = useState<Record<string, string>>({});

  // New item form
  const [title, setTitle] = useState("");
  const [category, setCategory] = useState("رویی");
  const [rawNote, setRawNote] = useState("");
  const [attrsText, setAttrsText] = useState("{}");
  const [imagePath, setImagePath] = useState<string | null>(null);
  const [imagePreview, setImagePreview] = useState<string | null>(null);

  // Smart suggestion query
  const [query, setQuery] = useState("برای جلسه کاری نیمه‌رسمی چی بپوشم؟");
  const [suggestion, setSuggestion] = useState<string | null>(null);

  const loadCollections = useCallback(async () => {
    try {
      const list = await CompassApi.listItemCollections();
      setCollections(list);
      setActiveColId((prev) => prev && list.some((c) => c.id === prev) ? prev : list[0]?.id ?? null);
    } catch (e) {
      onToast(`خطا در خواندن مجموعه‌ها: ${String(e)}`);
    }
  }, [onToast]);

  const loadItems = useCallback(async (colId: string | null) => {
    if (!colId) {
      setItems([]);
      return;
    }
    try {
      const list = await CompassApi.listCatalogItems(colId);
      setItems(list);
    } catch (e) {
      onToast(`خطا در خواندن آیتم‌ها: ${String(e)}`);
    }
  }, [onToast]);

  useEffect(() => {
    void loadCollections();
  }, [loadCollections]);

  useEffect(() => {
    void loadItems(activeColId);
  }, [activeColId, loadItems]);

  const handleSeedWardrobe = async () => {
    try {
      const col = await CompassApi.seedSampleWardrobe();
      await loadCollections();
      setActiveColId(col.id);
      await loadItems(col.id);
      onToast("مجموعه نمونه «کمد لباس» با ۳ آیتم تستی آماده شد.");
    } catch (e) {
      onToast(`خطا در ساخت کمد نمونه: ${String(e)}`);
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
      setImagePath(saved);
      setImagePreview(b64);
    } catch (err) {
      onToast(`خطا در ذخیره تصویر آیتم: ${String(err)}`);
    }
    e.target.value = "";
  };

  const handleAddItem = async () => {
    if (!activeColId) {
      onToast("ابتدا یک مجموعه بسازید یا نمونه «کمد لباس» را فعال کنید.");
      return;
    }
    if (!title.trim()) {
      onToast("عنوان آیتم را وارد کنید.");
      return;
    }
    try {
      await CompassApi.upsertCatalogItem({
        collectionId: activeColId,
        title: title.trim(),
        category: category.trim() || "GENERAL",
        rawNote: rawNote.trim(),
        transcriptText: "",
        imagePath,
        attributesJson: attrsText.trim() || "{}",
      });
      setTitle("");
      setRawNote("");
      setImagePath(null);
      setImagePreview(null);
      await loadItems(activeColId);
      await loadCollections();
      onToast("آیتم جدید آفلاین ذخیره شد.");
    } catch (e) {
      onToast(`خطا در ذخیره آیتم: ${String(e)}`);
    }
  };

  const handleSuggest = async () => {
    if (!activeColId) return;
    try {
      const res = await CompassApi.suggestFromCollectionLocal(activeColId, query);
      setSuggestion(res);
    } catch (e) {
      onToast(`خطا در پیشنهادگیری: ${String(e)}`);
    }
  };

  const ensurePreview = async (path: string) => {
    if (mediaCache[path]) return;
    try {
      const url = await CompassApi.readMediaBase64(path);
      setMediaCache((prev) => ({ ...prev, [path]: url }));
    } catch {
      // ignore
    }
  };

  return (
    <div className="h-full flex flex-col gap-3 p-3 text-right overflow-y-auto" dir="rtl">
      <div className="flex items-center justify-between gap-2 flex-wrap">
        <div className="flex items-center gap-2">
          <Shirt className="w-5 h-5 text-violet-400" />
          <h2 className="text-[14px] font-bold text-white">دیتابیس آیتم‌های شخصی (کمد لباس و کلکسیون)</h2>
        </div>
        <button
          type="button"
          onClick={handleSeedWardrobe}
          className="px-2.5 py-1 rounded-lg bg-violet-600 hover:bg-violet-500 text-white text-[11px] font-semibold flex items-center gap-1"
        >
          <Sparkles className="w-3.5 h-3.5" />
          <span>ساخت نمونه «کمد لباس»</span>
        </button>
      </div>

      {/* Collections strip */}
      <div className="flex items-center gap-2 overflow-x-auto pb-1">
        {collections.map((c) => (
          <button
            key={c.id}
            type="button"
            onClick={() => setActiveColId(c.id)}
            className={`shrink-0 px-3 py-1.5 rounded-xl border text-[11.5px] font-semibold ${
              c.id === activeColId
                ? "bg-violet-500/20 border-violet-400/50 text-white"
                : "bg-white/[0.03] border-white/[0.08] text-white/70"
            }`}
          >
            {c.name} <span className="text-[10px] text-white/45 font-mono">({c.item_count})</span>
          </button>
        ))}
        {collections.length === 0 && (
          <div className="text-[11.5px] text-white/45">
            هنوز مجموعه‌ای ندارید. دکمه «ساخت نمونه کمد لباس» را بزنید.
          </div>
        )}
      </div>

      {/* Add item form */}
      {activeColId && (
        <div className="rounded-2xl border border-white/[0.09] bg-[#151722] p-3 space-y-2">
          <div className="grid grid-cols-2 gap-2">
            <input
              value={title}
              onChange={(e) => setTitle(e.target.value)}
              placeholder="نام آیتم (مثلاً کاپشن مشکی)"
              className="rounded-lg bg-black/30 border border-white/10 px-2.5 py-1.5 text-[11.5px] text-white outline-none"
            />
            <input
              value={category}
              onChange={(e) => setCategory(e.target.value)}
              placeholder="دسته‌بندی (رویی / شلوار / کفش)"
              className="rounded-lg bg-black/30 border border-white/10 px-2.5 py-1.5 text-[11.5px] text-white outline-none"
            />
          </div>
          <input
            value={rawNote}
            onChange={(e) => setRawNote(e.target.value)}
            placeholder="توضیح متنی (رنگ، فصل، موقعیت استفاده...)"
            className="w-full rounded-lg bg-black/30 border border-white/10 px-2.5 py-1.5 text-[11.5px] text-white outline-none"
          />
          <input
            value={attrsText}
            onChange={(e) => setAttrsText(e.target.value)}
            placeholder='ویژگی‌های ساختاریافته JSON (اختیاری)'
            className="w-full rounded-lg bg-black/30 border border-white/10 px-2.5 py-1.5 text-[10.5px] font-mono text-white/75 outline-none"
            dir="ltr"
          />
          <div className="flex items-center gap-2 flex-wrap">
            <label className="cursor-pointer px-2.5 py-1.5 rounded-lg bg-white/[0.06] hover:bg-white/[0.12] border border-white/10 text-[11px] text-white/85 flex items-center gap-1.5">
              <Upload className="w-3.5 h-3.5 text-violet-300" />
              <span>{imagePath ? "تغییر عکس آیتم" : "افزودن عکس آیتم"}</span>
              <input type="file" accept="image/*" className="hidden" onChange={handlePickImage} />
            </label>
            {imagePreview && (
              <img src={imagePreview} alt="item" className="h-10 w-10 rounded-lg object-cover border border-white/15" />
            )}
            <button
              type="button"
              onClick={handleAddItem}
              className="mr-auto px-3 py-1.5 rounded-lg bg-emerald-600 hover:bg-emerald-500 text-white text-[11px] font-bold flex items-center gap-1"
            >
              <Plus className="w-3.5 h-3.5" />
              <span>ثبت آفلاین آیتم</span>
            </button>
          </div>
        </div>
      )}

      {/* Smart Outfit / Combination Suggestion */}
      {activeColId && (
        <div className="rounded-2xl border border-violet-400/25 bg-violet-500/[0.07] p-3 space-y-2">
          <div className="text-[11.5px] font-bold text-violet-200 flex items-center gap-1.5">
            <Sparkles className="w-3.5 h-3.5" />
            <span>پرسش و پیشنهاد ترکیبی از روی دیتابیس فعلی</span>
          </div>
          <div className="flex items-center gap-2">
            <input
              value={query}
              onChange={(e) => setQuery(e.target.value)}
              className="flex-1 rounded-lg bg-black/30 border border-white/10 px-2.5 py-1.5 text-[11.5px] text-white outline-none"
            />
            <button
              type="button"
              onClick={handleSuggest}
              className="px-3 py-1.5 rounded-lg bg-violet-600 hover:bg-violet-500 text-white text-[11px] font-semibold"
            >
              پیشنهاد بگیر
            </button>
          </div>
          {suggestion && (
            <div className="rounded-xl bg-black/30 border border-white/10 p-2.5 text-[11.5px] text-white/90 whitespace-pre-wrap leading-relaxed">
              {suggestion}
            </div>
          )}
        </div>
      )}

      {/* Items grid */}
      <div className="grid grid-cols-1 sm:grid-cols-2 gap-2">
        {items.map((it) => (
          <div key={it.id} className="rounded-xl border border-white/[0.08] bg-white/[0.025] p-2.5 space-y-1.5">
            <div className="flex items-start justify-between gap-2">
              <div>
                <span className="px-1.5 py-0.5 rounded bg-violet-500/20 text-violet-200 text-[9.5px] font-semibold ml-1.5">
                  {it.category}
                </span>
                <span className="text-[12px] font-bold text-white">{it.title}</span>
              </div>
              <button
                type="button"
                onClick={async () => {
                  await CompassApi.deleteCatalogItem(it.id);
                  if (activeColId) await loadItems(activeColId);
                  await loadCollections();
                }}
                className="p-1 rounded hover:bg-rose-500/20 text-white/40 hover:text-rose-300"
              >
                <Trash2 className="w-3.5 h-3.5" />
              </button>
            </div>
            {it.image_path && (
              mediaCache[it.image_path] ? (
                <img src={mediaCache[it.image_path]} alt={it.title} className="h-28 w-full rounded-lg object-cover border border-white/10" />
              ) : (
                <button
                  type="button"
                  onClick={() => ensurePreview(it.image_path!)}
                  className="text-[10.5px] text-violet-200 flex items-center gap-1"
                >
                  <ImageIcon className="w-3 h-3" />
                  <span>نمایش عکس آیتم</span>
                </button>
              )
            )}
            {it.raw_note && <p className="text-[11px] text-white/75">{it.raw_note}</p>}
            {it.attributes_json && it.attributes_json !== "{}" && (
              <pre className="text-[9.5px] font-mono text-emerald-200/80 bg-black/30 rounded p-1.5 overflow-x-auto" dir="ltr">
                {it.attributes_json}
              </pre>
            )}
          </div>
        ))}
      </div>
    </div>
  );
}
