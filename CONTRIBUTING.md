# Contributing to Renad (ريناد)

Thank you for helping build **Renad** — a dual-syntax (English & Arabic) programming language written in Rust with zero dependencies.

## Ways to Contribute
- **Report bugs or edge cases:** Open an issue with a minimal `.rn` snippet and the exact command you ran.
- **Test on your OS:** Run `cargo test` and `cargo build --release` on Linux, macOS, or Windows, plus `renad build` with GCC/Clang.
- **Expand the standard library:** Add clean built-ins to both `src/interpreter.rs` and `src/codegen_c.rs`, and update `src/translator.rs` and `src/typechecker.rs`.
- **Improve the Playground:** Edit `docs/index.html` (served directly via GitHub Pages).

## Local Check Before Opening a PR
```bash
cargo test
cargo build --release
```

---

# المساهمة في لغة ريناد (Renad)

شكراً لمساهمتك في تطوير **ريناد**. يمكنك المساهمة عبر:
- الإبلاغ عن الأخطاء بمثال `.rn` صغير يوضح المشكلة.
- تشغيل الاختبارات `cargo test` على Linux أو macOS أو Windows.
- تطوير المكتبة القياسية ومولّد كود C99 وفاحص الأنواع معاً.
- تحسين واجهة التجربة التفاعلية داخل `docs/index.html`.
