# Mab-Compass Design System (v4.0 — Native Antigravity Specification)

> **سند مرجع قطعی و قرارداد اجرایی رابط کاربری (UI Contract)** برای `Mab-Compass` (`Tauri v2 + React + TypeScript + Tailwind CSS`).
> این سند جایگزین نسخه `v3.0 Anytype` است و برای حذف کامل ظاهر «قالب هوش مصنوعی» و رسیدن به چگالی، سکوت بصری و کیفیت بومی پنل **Google Antigravity** تدوین شده است.

## ۰. قوانین منع مطلق (Anti-AI-Slop Guardrails)

ایجنت در زمان پیاده‌سازی یا ویرایش هر کامپوننتی در `src/` **موظف** به رعایت این ممنوعیت‌هاست:

1. **ممنوعیت رنگین‌کمان آیکون‌ها (Zero Rainbow Icons):** استفاده از رنگ‌های پراکنده Tailwind (`text-blue-400`, `text-indigo-400`, `text-purple-400`, `text-emerald-400`, `text-amber-400`, `text-cyan-400`, `text-violet-300`) روی آیکون‌های سایدبار، تب‌های پنل راست و نوار عنوان **ممنوع** است. تمام آیکون‌های ناوبری باید مونوکروم (`text-[var(--ag-text-muted)]` و در هاور `text-[var(--ag-text-primary)]`) باشند.
2. **ممنوعیت خاکستری آبی‌دار (No Slate/Navy Tint):** تمام سطوح پس‌زمینه باید خاکستری خنثی واقعی (Achromatic Neutral) باشند. رنگ‌های `#131418`، `#18191E`، `#252732` و `#2D303D` حذف می‌شوند.
3. **ممنوعیت سایه، گرادینت و Glow:** استفاده از `shadow-sm`، `shadow-lg`، `shadow-2xl`، `mab-glow-focus`، `bg-gradient-*` و `box-shadow` رنگی دور فیلدها در پنل‌های ثابت **ممنوع** است (سایه فقط برای Popover/Modal شناور مجاز است). تفکیک سطوح صرفاً با اختلاف روشنایی ۲ تا ۴ درصدی و خط `1px solid var(--ag-border-subtle)` انجام می‌شود.
4. **قانون ۹۵٪ مونوکروم:** رنگ فقط در سه جای دقیق مجاز است:
   - چیپ‌های کد و لینک فایل داخل متن (آبی یخی آرام `#8AB4F8` روی پس‌زمینه `#1A1D24`)
   - نقطه وضعیت ۶ پیکسلی اتصال (سبز/قرمز بدون کپسول رنگی شلوغ)
   - هشدارهای واقعی سیستم یا خطای مسدودکننده (به‌صورت مینیمال، نه کارت‌های بزرگ رنگی)
5. **ممنوعیت هدرهای تو در تو (No Stacked Chrome):** زیر `AntigravityTitlebar` نباید نوار `26px` یا `38px` اضافه با دکمه‌های جابجایی ستون (`فهرست`, `GripVertical`) نمایش داده شود. کنترل‌های جابجایی ستون فقط با هاور روی لبه‌ی بالا یا داخل منوی تنظیمات چیدمان مخفی می‌شوند.
6. **ممنوعیت سفید خالص روی متن بدنه:** به‌جای `text-white` (`#FFFFFF`) برای متن عادی، از `#E4E4E7` استفاده شود تا در دارک‌مود پخش نور (Halation) ایجاد نشود.

## ۱. جدول توکن‌های واقعی (Antigravity True-Neutral Tokens)

این مقادیر جایگزین `:root` در `src/styles/globals.css` و بخش `colors.mab` در `tailwind.config.js` می‌شوند:

| توکن CSS | مقدار دقیق | کاربرد در رابط کاربری |
| :--- | :--- | :--- |
| `--ag-bg-canvas` | `#0B0B0C` | بوم مرکزی چت (`AntigravityChatPane`) |
| `--ag-bg-chrome` | `#111112` | نوار عنوان (`AntigravityTitlebar`)، سایدبار چپ و پنل راست |
| `--ag-bg-surface` | `#161618` | کارت‌های آرتیفکت، پیام کاربر، باکس تایپ (Composer) |
| `--ag-bg-hover` | `#1E1E20` | هاور ردیف‌های سایدبار، دکمه‌های Ghost، تب‌های غیرفعال |
| `--ag-bg-active` | `#242427` | آیتم فعال سایدبار، تب فعال پنل راست |
| `--ag-bg-elevated` | `#1C1C1F` | منوهای Popover، دراپ‌داون مدل و مودال‌ها |
| `--ag-border-subtle` | `rgba(255, 255, 255, 0.065)` | جداکننده ۱ پیکسلی بین ۳ ستون و کارت‌ها |
| `--ag-border-default` | `rgba(255, 255, 255, 0.10)` | حاشیه باکس تایپ و فیلدهای ورودی |
| `--ag-border-focus` | `rgba(255, 255, 255, 0.22)` | حاشیه حالت فوکوس (بدون Glow آبی) |
| `--ag-text-primary` | `#E4E4E7` | متن اصلی پیام‌ها، عناوین فعال |
| `--ag-text-secondary` | `#A1A1AA` | زیرمتن کارت‌ها، آیتم‌های غیرفعال سایدبار |
| `--ag-text-muted` | `#63636B` | زمان‌ها (`3m`, `1mo`)، آیکون‌های سایدبار، لیبل `Projects` |
| `--ag-code-fg` | `#8AB4F8` | متن inline code و نام فایل‌ها داخل متن |
| `--ag-code-bg` | `rgba(138, 180, 248, 0.10)` | پس‌زمینه چیپ inline code |
| `--ag-send-bg` | `#F4F4F5` | پس‌زمینه دکمه دایره‌ای ارسال در کادر پایین |
| `--ag-send-fg` | `#0B0B0C` | آیکون داخل دکمه ارسال |

## ۲. ابعاد و چگالی دسکتاپی (IDE-Grade Density)

| المان | مقدار استاندارد |
| :--- | :--- |
| ارتفاع `AntigravityTitlebar` | `36px` |
| عرض پیش‌فرض `AntigravitySidebar` | `248px` |
| ارتفاع هر ردیف پروژه / چت در سایدبار | `28px` (پدینگ `px-2.5`، گوشه `rounded-[6px]`) |
| فونت آیتم‌های سایدبار | `12.5px` (زمان‌ها `11px` با `tabular-nums`) |
| فونت متن چت فارسی | `13.5px` با `line-height: 1.72` (`Vazirmatn`) |
| فونت کد و مسیر فایل | `12px` (`JetBrains Mono`) |
| انحنای گوشه کارت‌ها و پیام کاربر | `10px` (`rounded-[10px]`) |
| انحنای گوشه باکس تایپ (Composer) | `12px` (`rounded-[12px]`) |
| ضخامت و سایز آیکون‌ها | `14px` (`w-3.5 h-3.5`) با `strokeWidth={1.6}` |

## ۳. نقشه ریفکتور دقیق روی فایل‌های فعلی `mab-compass`

### ۳.۱. `src/styles/globals.css` و `tailwind.config.js`
- تعریف توکن‌های `--ag-*` در `:root` و نگاشت متغیرهای قدیمی `--mab-bg-*` به آن‌ها برای حفظ سازگاری با سایر ویوها.
- حذف `box-shadow` از `.mab-card` و `.mab-card-interactive` و کاهش `border-radius` از `14px` به `10px`.
- حذف `box-shadow: 0 0 0 3px rgba(59, 130, 246, 0.18)` از `.mab-input:focus` و جایگزینی با `border-color: var(--ag-border-focus)`.
- تبدیل `.mab-btn-primary` از دکمه آبی براق با `inset shadow` و `translateY` به دکمه تخت و باوقار (`bg-[#ECECEE] text-[#0B0B0C] hover:bg-white` برای اکشن اصلی، یا `bg-[#242427] text-[#E4E4E7] border border-white/[0.09] hover:bg-[#2C2C30]` برای اکشن ثانویه).

### ۳.۲. `src/components/AntigravityTitlebar.tsx`
- پس‌زمینه `bg-[#111112]`، ارتفاع `h-[36px]`، خط پایین `border-b border-white/[0.065]`.
- حذف رنگ‌های `text-blue-400` و `text-emerald-400` از آیکون‌های `Compass`, `RefreshCw`, `FileSpreadsheet`, `Terminal`. همه آیکون‌ها `text-white/50 hover:text-white/90 hover:bg-white/[0.06]`.
- تبدیل دکمه اتصال مدل از کپسول رنگی (`bg-emerald-500/10 border-emerald-500/25`) به یک دکمه Ghost مینیمال با نقطه `6px` سبز/قرمز و متن `text-white/55`.
- بردکرامب وسط صفحه دقیقاً شبیه آنتی‌گراویتی: نام پروژه با `text-white/50`، جداکننده `/` با `text-white/25`، و عنوان چت با `text-white/85 font-medium`.

### ۳.۳. `src/components/AntigravitySidebar.tsx`
- پس‌زمینه `bg-[#111112]`، حذف کامل نوار `26px` بالایی (`فهرست` و `GripVertical`).
- **خلوت‌سازی بالای سایدبار:** به‌جای چیدن ۱۰ لینک رنگی `quickLinks` بالای `Projects`، فقط ۳ اکشن اصلی و مونوکروم در بالا بمانند (مثلاً `+ گفتگوی جدید`، `ثبت سریع`، و یک کشوی جمع‌شونده `ابزارها و نماها` که بقیه ۱۰ ویو داخلش باشند و به‌صورت پیش‌فرض بسته باشد) تا بخش `Projects` بلافاصله دیده شود.
- حذف کامل `accentClass` رنگی از آرایه `quickLinks`. همه آیکون‌ها `text-white/45` و در حالت فعال `text-white/85`.
- آیتم فعال چت در لیست پروژه‌ها: پس‌زمینه تخت `bg-[#242427]`، متن `text-[#E4E4E7]`، گوشه `rounded-[6px]`، و زمان سمت راست (`3m`, `1mo`) با `text-[11px] text-white/35 font-mono`.

### ۳.۴. `src/components/AntigravityChatPane.tsx`
- پس‌زمینه `bg-[#0B0B0C]`.
- **حذف نوار هدر دوم (`min-h-[38px]`):** عنوان چت و نام پروژه همین الان در `AntigravityTitlebar` هست. سوییچر `COPILOT / VAULT` و دکمه حافظه به‌شکل خیلی جمع‌وجور در گوشه بالای کادر تایپ یا نوار ابزار اصلی ادغام شوند تا صفحه چت دو تا هدر روی هم نداشته باشد.
- **حداکثر عرض خوانش (Reading Measure):** محتوای چت داخل `max-w-[760px] mx-auto w-full px-5` قرار بگیرد تا متن در مانیتور عریض کش نیاید.
- **پیام کاربر:** `rounded-[10px] bg-[#161618] border border-white/[0.07] px-3.5 py-2.5 text-[13.5px] text-[#E4E4E7]`.
- **کارت‌های آرتیفکت (`written_artifacts`):** دقیقاً شبیه کارت `Implementation Plan` در آنتی‌گراویتی: `rounded-[10px] bg-[#131315] hover:bg-[#19191C] border border-white/[0.08] px-3.5 py-2.5` بدون `shadow-sm` و بدون بج `bg-cyan-500/10`. آیکون فایل مونوکروم `text-white/65` و عنوان `text-[13px] font-medium text-[#E4E4E7]`.
- **باکس تایپ پایین (Composer):** `rounded-[12px] bg-[#161618] border border-white/[0.10] focus-within:border-white/[0.22]` بدون `shadow-lg`. نوار ابزار پایین کامپوزر مونوکروم با دکمه ارسال دایره‌ای سفید (`w-7 h-7 rounded-full bg-[#F4F4F5] text-[#0B0B0C]`).

### ۳.۵. `src/components/AntigravityRightCanvas.tsx`
- پس‌زمینه `bg-[#111112]` با خط جداکننده سمت چپ `border-l border-white/[0.065]`.
- در تابع `getTabIcon`: حذف تمام رنگ‌های `text-emerald-400`, `text-purple-400`, `text-amber-400`, `text-indigo-300`, `text-cyan-400` و یکدست‌سازی همه به `text-white/55` (در تب فعال `text-white/90`).
- نوار تب‌ها `h-[36px]` بدون هیچ دکمه اضافه یا شلوغی بصری.

### ۳.۶. `src/components/ui/MarkdownRenderer.tsx`
- چیپ inline code در `renderInline`: تغییر از `bg-white/[0.08] text-[#E2E8F0]` به استایل امضادار آنتی‌گراویتی:
  `bg-[#1A1D24] border border-white/[0.06] text-[#8AB4F8] px-1.5 py-[1px] rounded-[4px] font-mono text-[12px]`.
- متن پاراگراف‌ها: `text-[#E4E4E7] text-[13.5px] leading-[1.72]`.
- تیترها: `text-[#F4F4F5]` با وزن `font-semibold` (نه `font-bold text-white` زننده).

## ۴. پرامپت آماده برای دادن به آنتی‌گراویتی

بعد از کپی کردن این فایل به جای `MAB_DESIGN_SYSTEM.md` در ریشه پروژه، دقیقاً این دستور را به آنتی‌گراویتی بده:

```text
فایل MAB_DESIGN_SYSTEM.md در ریشه پروژه به نسخه v4.0 (Native Antigravity Specification) به‌روزرسانی شده است.
لطفاً بدون تغییر در منطق بیزینس، APIهای Tauri/Rust یا استیت‌ها، فقط لایه UI فایل‌های زیر را دقیقاً مطابق بخش‌های ۰ تا ۳ این سند ریفکتور کن:
1. src/styles/globals.css و tailwind.config.js
2. src/components/AntigravityTitlebar.tsx
3. src/components/AntigravitySidebar.tsx
4. src/components/AntigravityChatPane.tsx
5. src/components/AntigravityRightCanvas.tsx
6. src/components/ui/MarkdownRenderer.tsx

قوانین سخت‌گیرانه:
- هیچ رنگ Tailwind هاردکد شده روی آیکون‌های ناوبری/تب‌ها (مثل text-blue-400, text-purple-400, text-emerald-400, text-amber-400) باقی نماند.
- هیچ shadow-lg / shadow-sm / glow روی پنل‌ها و کارت‌های تخت نباشد.
- بعد از اعمال تغییرات، `npm run build` (یا `tsc && vite build`) را اجرا کن و تایید کن بدون خطا بیلد می‌شود.
```
