<div align="center">

# ريناد | Renad `v0.6.1`

**لغة برمجة ثنائية الصياغة (العربية + الإنجليزية) مكتوبة بلغة Rust بدون أي مكتبات خارجية**

<p align="center">
  <a href="https://alkhalidcybergroup-ux.github.io/renad/"><img src="https://img.shields.io/badge/Live%20Playground-Try%20in%20Browser-e84e1b?style=for-the-badge" alt="Live Playground" /></a>
  <a href="https://github.com/alkhalidcybergroup-ux/renad/releases/tag/v0.6.1"><img src="https://img.shields.io/badge/Release-v0.6.1-15803d?style=for-the-badge" alt="Release v0.6.1" /></a>
  <a href="LICENSE"><img src="https://img.shields.io/badge/License-MIT-blue?style=for-the-badge" alt="License MIT" /></a>
</p>
</div>

<div dir="rtl">

## عن اللغة

**ريناد (Renad)** لغة برمجة حديثة ثنائية الصياغة (**العربية + الإنجليزية**) مكتوبة بالكامل بلغة **Rust** بدون أي تبعيات خارجية، تجمع بين بساطة الكتابة مثل Python والترجمة إلى **ISO C99** لبناء ملفات تنفيذية أصلية سريعة.

### أبرز المميزات (الإصدار `v0.6.1`)
- **صياغة مزدوجة حقيقية:** اكتب الكود بالعربية أو الإنجليزية مع ترجمة فورية متبادلة (`translate`).
- **فاحص أنواع ثابت (`Type Checker`):** يلتقط أخطاء الأنواع قبل التشغيل.
- **مولّد كود قياسي (`ISO C99`):** مع مدير ذاكرة **Arena** لتفريغ الذاكرة تلقائياً.
- **دعم متكامل:** القوائم، القواميس، الاستيراد، مرادفات `وإذا` / `واذا`، ومنسّق كود (`fmt`)، ووضع تفاعلي (`repl`).
- **مكتبة قياسية من 8 دوال:** `input`/`أدخل`، `read_file`/`اقرأ_ملف`، `write_file`/`اكتب_ملف`، `abs`/`مطلق`، `sqrt`/`جذر`، `floor`/`أرضية`، `ceil`/`سقف`، `exit`/`خروج`.
- **بيئة تجربة مباشرة:** جرّبها الآن في المتصفح بدون أي تثبيت عبر [رابط التجربة التفاعلية](https://alkhalidcybergroup-ux.github.io/renad/).

### البناء والتشغيل السريع

</div>

```bash
cargo test
cargo build --release

cargo run -- check examples/typecheck_demo.rn
cargo run -- run examples/v06_stdlib.rn
cargo run -- run examples/v04_ar.rn
cargo run -- fmt examples/v06_stdlib.rn
cargo run -- build examples/v04_ar.rn -o v04_ar
cargo run -- translate en examples/v04_ar.rn
cargo run -- repl
