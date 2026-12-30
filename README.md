# ريناد (Renad) v0.7.0 — Release Package

لغة برمجة ثنائية الصياغة (**العربية + الإنجليزية**) مكتوبة بلغة **Rust** بدون أي مكتبات خارجية، تجمع بين سهولة الكتابة مثل Python والترجمة إلى **C99** لبناء ملفات تنفيذية أصلية سريعة.

## محتويات الحزمة الجاهزة للنشر
- **`src/`:** النواة الكاملة (`lexer`, `parser`, `ast`, `typechecker`, `interpreter`, `codegen_c`, `translator`, `formatter`, `main`).
- **`examples/`:** 9 أمثلة جاهزة بالعربية والإنجليزية (دوال، مصفوفات، قواميس، وحدات، فحص أنواع).
- **`docs/index.html`:** بيئة التجربة التفاعلية في المتصفح (جاهزة للتشغيل على **GitHub Pages** مباشرةً من مجلد `/docs`).
- **`.github/workflows/ci.yml`:** أتمتة اختبار وبناء اللغة على Linux وmacOS وWindows.
- **`LICENSE` (MIT)** و**`CONTRIBUTING.md`** و**`.gitignore`**.

## البناء والتشغيل السريع
```bash
cargo test
cargo build --release
```

### الأوامر الأساسية
```bash
cargo run -- check examples/typecheck_demo.rn
cargo run -- run examples/v06_stdlib.rn
cargo run -- fmt examples/v06_stdlib.rn
cargo run -- build examples/v04_ar.rn -o v04_ar
cargo run -- emit-c examples/v04_ar.rn
cargo run -- translate en examples/v04_ar.rn
cargo run -- repl
```

## النشر على GitHub في 3 خطوات
1. أنشئ مستودعاً جديداً باسم `renad` على GitHub وارفع هذه الملفات.
2. من إعدادات المستودع: **Settings → Pages → Source: Deploy from branch → `main` / `/docs`** لتفعيل رابط التجربة التفاعلية `docs/index.html` مجاناً.
3. سيبدأ **GitHub Actions** تلقائياً بفحص الاختبارات وبناء النسخ التنفيذية على الأنظمة الثلاثة.

## أبرز تحسينات الإصدار v0.7.0
- دعم كامل لمرادف **`وإذا` / `واذا`** (`elif`) في التحليل والترجمة العكسية.
- دعم الدوال القياسية الثمانية في **فاحص الأنواع** و**المفسّر** و**مولّد C99**: `input`/`أدخل`، `read_file`/`اقرأ_ملف`، `write_file`/`اكتب_ملف`، `abs`/`مطلق`، `sqrt`/`جذر`، `floor`/`أرضية`، `ceil`/`سقف`، `exit`/`خروج`.
- ترقية مولّد **C99** ليتوافق مع المعيار القياسي الصارم (`ISO C99` بدون امتدادات GNU) مع مدير ذاكرة **Arena** وتفريغ تلقائي عند الخروج.
- إصلاح تشغيل الوحدات المستوردة عبر `renad run` بحيث تُحمّل قبل فحص الأنواع.
- إصلاح التغطية المحلية (`let`) داخل الدوال وإرجاع القيم الفعلية في `and`/`or` مع التقييم الكسول (short-circuit).


## الجديد في الإصدار v0.7.0
- **ربط حقيقي مع C (`extern fn` / `خارجي دالة`)**: استدعاء دوال ومكتبات C الخارجية مباشرة من برامج `.rn` مع تمرير خيارات الربط:
  ```bash
  renad build examples/ffi_demo.rn --c examples/ffi_helper.c -o ffi_demo
  ./ffi_demo
  ```
- **رياضيات المحركات ثلاثية الأبعاد والفيزياء (16 دالة مدمجة أصلية)**: `vec3`/`متجه3`، `dot3`/`ضرب_نقطي3`، `cross3`/`ضرب_اتجاهي3`، `norm3`/`تطبيع3`، `dist3`/`مسافة3`، `sin`/`جا`، `cos`/`جتا`، `tan`/`ظا`، `atan2`/`ظا_عكسي`، `pow`/`أس`، `min`/`أدنى`، `max`/`أقصى`، `clamp`/`حصر`، `lerp`/`مزج`، `rand`/`عشوائي`، `time_ms`/`الوقت_مللي`.
- **إسناد متداخل حقيقي**: دعم `grid[0][1] = 99` في المفسّر وبيئة C99 معاً.
- **قالب لعبة 3D جاهز (raylib)**: راجع `examples/game3d_raylib.rn` و`examples/physics_3d_sim.rn`.
