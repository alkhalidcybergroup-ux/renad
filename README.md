<div align="center">

# Renad (ريناد) `v0.7.0`

**Zero-dependency, bilingual (English / Arabic) programming language written in pure Rust.**  
Static type checking · Instant interpreter · Native C FFI · 3D physics math · Arena-managed ISO C99 codegen

<p align="center">
  <a href="https://github.com/alkhalidcybergroup-ux/renad/actions"><img src="https://img.shields.io/github/actions/workflow/status/alkhalidcybergroup-ux/renad/ci.yml?branch=main&label=CI&style=for-the-badge" alt="CI Status" /></a>
  <a href="https://github.com/alkhalidcybergroup-ux/renad/releases/tag/v0.7.0"><img src="https://img.shields.io/badge/Release-v0.7.0-0ea5e9?style=for-the-badge" alt="Release v0.7.0" /></a>
  <a href="https://alkhalidcybergroup-ux.github.io/renad/"><img src="https://img.shields.io/badge/Live_Playground-Try_Now-10b981?style=for-the-badge" alt="Live Playground" /></a>
  <a href="LICENSE"><img src="https://img.shields.io/badge/License-MIT-64748b?style=for-the-badge" alt="License MIT" /></a>
</p>

**[Try Live Playground](https://alkhalidcybergroup-ux.github.io/renad/)** · **[Latest Release](https://github.com/alkhalidcybergroup-ux/renad/releases/tag/v0.7.0)** · **[Contributing](CONTRIBUTING.md)**

</div>

## Why Renad?

Renad lets you write code in **English** or **Arabic** using the exact same AST, static type checker, interpreter, and **ISO C99** compiler — with **zero external crates** in `Cargo.toml`. You can translate any `.rn` file back and forth between Arabic and English with one command.

## Key Features (`v0.7.0`)

- **Real C FFI (`extern fn` / `خارجي دالة`)**: Call external C functions and system libraries (such as **raylib**, **SQLite**, or custom `.c` files) directly from `.rn` source with safe C99 conversion wrappers.
- **16 Native 3D & Physics Math Builtins**: Consistent across the Rust interpreter, ISO C99 runtime, and browser playground (`vec3`, `dot3`, `cross3`, `norm3`, `dist3`, `sin`, `cos`, `tan`, `atan2`, `pow`, `min`, `max`, `clamp`, `lerp`, `rand`, `time_ms` — plus full Arabic aliases).
- **True Nested Indexing**: Mutate nested lists and maps in place (`grid[0][1] = 99`) in both the interpreter and generated C99.
- **Arena-Managed ISO C99 Codegen**: Generates clean, portable C99 with UTF-8 Arabic identifier/string support and compiles natively with `cc` / `gcc` / `clang`.
- **Developer Tooling Built In**: `run`, `check`, `fmt`, `translate`, `emit-c`, `build`, `repl`, `tokens`, and `ast`.

## Quick Start

```bash
# Run tests (17 unit tests)
cargo test

# Run the standalone 3D physics simulation
cargo run -- run examples/physics_3d_sim.rn

# Compile & run with real C FFI
cargo run -- build examples/ffi_demo.rn --c examples/ffi_helper.c -o ffi_demo
./ffi_demo

# Build a 3D game starter linked to raylib (requires libraylib-dev)
cargo run -- build examples/game3d_raylib.rn -lraylib -o game3d

# Translate Arabic <-> English
cargo run -- translate en examples/v04_ar.rn
cargo run -- translate ar examples/v04_en.rn
```

## Example — Dual Syntax & 3D Vectors

```python
let right = vec3(1, 0, 0)
let up = vec3(0, 1, 0)
let forward = cross3(right, up)
print("Forward:", forward)

extern fn renad_c_kinetic_energy(mass: num, speed: num) -> num
print("KE:", renad_c_kinetic_energy(2, 10))
```

## Project Layout

| Path | Description |
| :--- | :--- |
| `src/` | Pure Rust compiler modules (`token`, `lexer`, `ast`, `parser`, `typechecker`, `interpreter`, `codegen_c`, `formatter`, `translator`, `main`) |
| `examples/` | Ready-to-run EN/AR scripts, C FFI demo (`ffi_demo.rn` + `ffi_helper.c`), `physics_3d_sim.rn`, and `game3d_raylib.rn` |
| `docs/index.html` | Zero-install interactive browser playground hosted on GitHub Pages |
| `.github/workflows/ci.yml` | Automated CI testing on Linux (`ubuntu-latest`) and Windows (`windows-latest`) |

<div dir="rtl">

## نبذة بالعربية

**ريناد (Renad)** لغة برمجة مفتوحة المصدر ثنائية الصياغة (**العربية + الإنجليزية**) مكتوبة بالكامل بلغة **Rust** بدون أي تبعيات خارجية، مع فاحص أنواع ثابت، مفسّر فوري، أداة ترجمة متبادلة، منسّق كود، ومولّد كود **ISO C99** مع إدارة ذاكرة Arena.

في الإصدار **v0.7.0** أصبحت اللغة تدعم **الربط الحقيقي مع C (`extern fn` / `خارجي دالة`)** لربط مكتبات مثل **raylib** و**SQLite**، و**16 دالة مدمجة لرياضيات المحركات ثلاثية الأبعاد والفيزياء**، والإسناد المتداخل `grid[0][1] = 99`. جرّبها فوراً من المتصفح عبر [بيئة التجربة التفاعلية](https://alkhalidcybergroup-ux.github.io/renad/)، أو اطّلع على دليل المساهمة في [CONTRIBUTING.md](CONTRIBUTING.md).

</div>

## License

Released under the [MIT License](LICENSE).
