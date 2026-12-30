mod ast;
mod codegen_c;
mod formatter;
mod interpreter;
mod lexer;
mod parser;
mod token;
mod translator;
mod typechecker;

use std::collections::HashSet;
use std::env;
use std::fs;
use std::io::{self, Write};
use std::path::{Path, PathBuf};
use std::process::{self, Command};

use ast::Stmt;
use codegen_c::CCodegen;
use formatter::format_source;
use interpreter::Interpreter;
use lexer::Lexer;
use parser::Parser;
use translator::{translate_source, TargetLang};
use typechecker::TypeChecker;

fn main() {
    let args: Vec<String> = env::args().collect();

    if args.len() == 1 {
        run_repl();
        return;
    }

    match args[1].as_str() {
        "fmt" => {
            if args.len() < 3 {
                eprintln!("الاستخدام: renad fmt <file.rn> [--write]");
                process::exit(1);
            }
            let path = &args[2];
            let source = read_file_or_exit(path);
            let formatted = format_source(&source);
            if args.iter().any(|a| a == "--write" || a == "-w") {
                if let Err(err) = fs::write(path, &formatted) {
                    eprintln!("تعذّر حفظ الملف '{}': {}", path, err);
                    process::exit(1);
                }
                println!("✓ تم تنسيق الملف: {}", path);
            } else {
                print!("{}", formatted);
            }
        }
        "check" => {
            if args.len() < 3 {
                eprintln!("الاستخدام: renad check <file.rn>");
                process::exit(1);
            }
            match check_file(&args[2]) {
                Ok(()) => println!("✓ فحص الأنواع سليم: لا توجد أخطاء في '{}'", args[2]),
                Err(errs) => {
                    for e in errs {
                        eprintln!("{}", e);
                    }
                    process::exit(1);
                }
            }
        }
        "run" => {
            if args.len() < 3 {
                eprintln!("الاستخدام: renad run <file.rn>");
                process::exit(1);
            }
            if let Err(err) = run_file(&args[2]) {
                eprintln!("{}", err);
                process::exit(1);
            }
        }
        "emit-c" => {
            if args.len() < 3 {
                eprintln!("الاستخدام: renad emit-c <file.rn>");
                process::exit(1);
            }
            if let Err(errs) = check_file(&args[2]) {
                for e in errs {
                    eprintln!("{}", e);
                }
                process::exit(1);
            }
            match compile_file_to_c(&args[2]) {
                Ok(c_code) => print!("{}", c_code),
                Err(err) => {
                    eprintln!("{}", err);
                    process::exit(1);
                }
            }
        }
        "build" => {
            if args.len() < 3 {
                eprintln!("الاستخدام: renad build <file.rn> [-o <output>] [--c <extra.c>] [-l <lib>] [-L <dir>] [-I <dir>]");
                process::exit(1);
            }
            let input_path = &args[2];
            let mut output_bin = default_output_name(input_path);
            let mut extra_c: Vec<String> = Vec::new();
            let mut link_flags: Vec<String> = Vec::new();
            let mut i = 3;
            while i < args.len() {
                if args[i] == "-o" && i + 1 < args.len() {
                    output_bin = args[i + 1].clone();
                    i += 2;
                } else if args[i] == "--c" && i + 1 < args.len() {
                    extra_c.push(args[i + 1].clone());
                    i += 2;
                } else if args[i] == "-l" && i + 1 < args.len() {
                    link_flags.push(format!("-l{}", args[i + 1]));
                    i += 2;
                } else if args[i] == "-L" && i + 1 < args.len() {
                    link_flags.push(format!("-L{}", args[i + 1]));
                    i += 2;
                } else if args[i] == "-I" && i + 1 < args.len() {
                    link_flags.push(format!("-I{}", args[i + 1]));
                    i += 2;
                } else if args[i].starts_with("-l") || args[i].starts_with("-L") || args[i].starts_with("-I") {
                    link_flags.push(args[i].clone());
                    i += 1;
                } else {
                    i += 1;
                }
            }
            if let Err(errs) = check_file(input_path) {
                for e in errs {
                    eprintln!("{}", e);
                }
                process::exit(1);
            }
            let c_code = match compile_file_to_c(input_path) {
                Ok(c) => c,
                Err(err) => {
                    eprintln!("{}", err);
                    process::exit(1);
                }
            };
            let c_path = format!("{}.c", output_bin);
            if let Err(err) = fs::write(&c_path, &c_code) {
                eprintln!("تعذّرت كتابة ملف C المؤقت '{}': {}", c_path, err);
                process::exit(1);
            }
            if let Err(err) = invoke_c_compiler(&c_path, &output_bin, &extra_c, &link_flags) {
                eprintln!("{}", err);
                eprintln!("(تم حفظ كود C المولّد في '{}' للفحص)", c_path);
                process::exit(1);
            }
            println!("تم بناء الملف التنفيذي الأصلي بنجاح: {}", output_bin);
        }
        "repl" => run_repl(),
        "translate" => {
            if args.len() < 4 {
                eprintln!("الاستخدام: renad translate <en|ar> <file.rn>");
                process::exit(1);
            }
            let target = match args[2].as_str() {
                "en" => TargetLang::English,
                "ar" => TargetLang::Arabic,
                other => {
                    eprintln!("لغة هدف غير مدعومة '{}'. استخدم 'en' أو 'ar'.", other);
                    process::exit(1);
                }
            };
            let source = read_file_or_exit(&args[3]);
            print!("{}", translate_source(&source, target));
        }
        "tokens" => {
            if args.len() < 3 {
                eprintln!("الاستخدام: renad tokens <file.rn>");
                process::exit(1);
            }
            let source = read_file_or_exit(&args[2]);
            match Lexer::new(&source).tokenize() {
                Ok(tokens) => {
                    for t in tokens {
                        println!("{:?}", t);
                    }
                }
                Err(e) => {
                    eprintln!("{}", e);
                    process::exit(1);
                }
            }
        }
        "ast" => {
            if args.len() < 3 {
                eprintln!("الاستخدام: renad ast <file.rn>");
                process::exit(1);
            }
            let source = read_file_or_exit(&args[2]);
            match Lexer::new(&source)
                .tokenize()
                .and_then(|t| Parser::new(t).parse())
            {
                Ok(stmts) => {
                    for s in stmts {
                        println!("{:#?}", s);
                    }
                }
                Err(e) => {
                    eprintln!("{}", e);
                    process::exit(1);
                }
            }
        }
        "help" | "--help" | "-h" => print_help(),
        path => {
            if let Err(err) = run_file(path) {
                eprintln!("{}", err);
                process::exit(1);
            }
        }
    }
}

fn check_file(file_path: &str) -> Result<(), Vec<String>> {
    let mut visited = HashSet::new();
    let stmts = load_with_imports(Path::new(file_path), &mut visited).map_err(|e| vec![e])?;
    let mut tc = TypeChecker::new();
    tc.check_program(&stmts).map_err(|errs| {
        errs.into_iter()
            .map(|e| format!("خطأ نوع [سطر {}]: {}", e.line, e.message))
            .collect()
    })
}

fn run_file(file_path: &str) -> Result<interpreter::Value, String> {
    let p = Path::new(file_path);
    let mut visited = HashSet::new();
    let stmts = load_with_imports(p, &mut visited)?;
    let mut tc = TypeChecker::new();
    if let Err(errs) = tc.check_program(&stmts) {
        let msgs: Vec<String> = errs
            .into_iter()
            .map(|e| format!("خطأ نوع [سطر {}]: {}", e.line, e.message))
            .collect();
        return Err(msgs.join("\n"));
    }
    let mut interp = Interpreter::new();
    if let Some(parent) = p.parent() {
        interp.set_base_dir(parent);
    }
    interp.exec_program(&stmts)
}

fn execute(source: &str, interp: &mut Interpreter) -> Result<interpreter::Value, String> {
    let tokens = Lexer::new(source).tokenize()?;
    let stmts = Parser::new(tokens).parse()?;
    let mut tc = TypeChecker::new();
    if let Err(errs) = tc.check_program(&stmts) {
        let msgs: Vec<String> = errs
            .into_iter()
            .map(|e| format!("خطأ نوع [سطر {}]: {}", e.line, e.message))
            .collect();
        return Err(msgs.join("\n"));
    }
    interp.exec_program(&stmts)
}

fn compile_file_to_c(file_path: &str) -> Result<String, String> {
    let mut visited = HashSet::new();
    let stmts = load_with_imports(Path::new(file_path), &mut visited)?;
    let mut gen = CCodegen::new();
    Ok(gen.generate(&stmts))
}

fn load_with_imports(path: &Path, visited: &mut HashSet<PathBuf>) -> Result<Vec<Stmt>, String> {
    let canonical = fs::canonicalize(path).unwrap_or_else(|_| path.to_path_buf());
    if visited.contains(&canonical) {
        return Ok(Vec::new());
    }
    visited.insert(canonical);

    let source = fs::read_to_string(path)
        .map_err(|e| format!("تعذّرت قراءة الملف '{}': {}", path.display(), e))?;
    let tokens = Lexer::new(&source).tokenize()?;
    let stmts = Parser::new(tokens).parse()?;
    let base_dir = path.parent().unwrap_or_else(|| Path::new("."));

    let mut expanded = Vec::new();
    for stmt in stmts {
        match stmt {
            Stmt::Import { path: imp_path, .. } => {
                let candidate = base_dir.join(&imp_path);
                let resolved = if candidate.exists() {
                    candidate
                } else {
                    PathBuf::from(&imp_path)
                };
                let mut child_stmts = load_with_imports(&resolved, visited)?;
                expanded.append(&mut child_stmts);
            }
            other => expanded.push(other),
        }
    }
    Ok(expanded)
}

fn default_output_name(input_path: &str) -> String {
    Path::new(input_path)
        .file_stem()
        .and_then(|s| s.to_str())
        .unwrap_or("renad_out")
        .to_string()
}

fn invoke_c_compiler(
    c_path: &str,
    output_bin: &str,
    extra_c: &[String],
    link_flags: &[String],
) -> Result<(), String> {
    let candidates = ["cc", "gcc", "clang"];
    for compiler in candidates {
        let mut cmd = Command::new(compiler);
        cmd.args(["-std=c99", "-O2", c_path]);
        for ec in extra_c {
            cmd.arg(ec);
        }
        cmd.arg("-lm");
        for flag in link_flags {
            cmd.arg(flag);
        }
        cmd.args(["-o", output_bin]);
        let status = cmd.status();
        match status {
            Ok(s) if s.success() => return Ok(()),
            Ok(s) => {
                return Err(format!(
                    "فشلت الترجمة عبر '{}' (رمز الخروج: {:?})",
                    compiler,
                    s.code()
                ));
            }
            Err(_) => continue,
        }
    }
    Err("لم يُعثر على مترجم C (cc / gcc / clang) على النظام".to_string())
}

fn run_repl() {
    println!("ريناد (Renad) v0.7.0 — اكتب 'exit' أو 'خروج' للإنهاء.");
    let mut interp = Interpreter::new();
    let stdin = io::stdin();
    let mut line = String::new();

    loop {
        print!("renad> ");
        let _ = io::stdout().flush();
        line.clear();
        if stdin.read_line(&mut line).unwrap_or(0) == 0 {
            break;
        }
        let trimmed = line.trim();
        if trimmed.is_empty() {
            continue;
        }
        if trimmed == "exit" || trimmed == "خروج" {
            break;
        }
        match execute(&line, &mut interp) {
            Ok(interpreter::Value::Null) => {}
            Ok(val) => println!("{}", val.format_display()),
            Err(err) => eprintln!("{}", err),
        }
    }
}

fn read_file_or_exit(path: &str) -> String {
    match fs::read_to_string(path) {
        Ok(content) => content,
        Err(err) => {
            eprintln!("تعذّرت قراءة الملف '{}': {}", path, err);
            process::exit(1);
        }
    }
}

fn print_help() {
    println!(
        "\
ريناد (Renad) v0.7.0 — لغة برمجة ثنائية الصياغة مع فاحص أنواع ومولّد C99 ومنسّق كود

الاستخدام:
  renad fmt <file.rn> [--write]     تنسيق ملف كود ريناد
  renad check <file.rn>             فحص الأنواع الثابتة قبل التشغيل أو البناء
  renad run <file.rn>               فحص وتشغيل ملف عبر المفسر
  renad build <file.rn> [-o <out>]  فحص ودمج الوحدات وبناء ملف تنفيذي أصلي (-O2)
  renad emit-c <file.rn>            عرض كود C99 المولّد
  renad repl                        الوضع التفاعلي
  renad translate <en|ar> <file.rn> تحويل الكود بين العربية والإنجليزية
  renad tokens <file.rn>            عرض الرموز (Tokens)
  renad ast <file.rn>               عرض الشجرة النحوية (AST)
  renad help                        عرض المساعدة"
    );
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_dual_syntax_translation_roundtrip() {
        let en = "fn add(a, b):\n    return a + b\nprint(add(2, 3))\n";
        let ar = translate_source(en, TargetLang::Arabic);
        assert!(ar.contains("دالة"));
        assert!(ar.contains("أرجع"));
        assert!(ar.contains("اطبع"));
        let back = translate_source(&ar, TargetLang::English);
        assert_eq!(back, en);
    }

    #[test]
    fn test_typechecker_catches_mismatch() {
        let src = "let x: num = \"hello\"\n";
        let tokens = Lexer::new(src).tokenize().unwrap();
        let stmts = Parser::new(tokens).parse().unwrap();
        let mut tc = TypeChecker::new();
        assert!(tc.check_program(&stmts).is_err());
    }

    #[test]
    fn test_interpreter_lists_and_loops() {
        let src = "nums = [1, 2, 3]\ntotal = 0\nfor x in nums:\n    total = total + x\ntotal\n";
        let mut interp = Interpreter::new();
        let res = execute(src, &mut interp).unwrap();
        assert_eq!(res.format_display(), "6");
    }

    #[test]
    fn test_c_codegen_emits_main() {
        let src = "دالة ضعف(س):\n    أرجع س * 2\nاطبع(ضعف(5))\n";
        let tokens = Lexer::new(src).tokenize().unwrap();
        let stmts = Parser::new(tokens).parse().unwrap();
        let mut gen = CCodegen::new();
        let c = gen.generate(&stmts);
        assert!(c.contains("int main(void)"));
        assert!(c.contains("rn_u_0"));
    }

    #[test]
    fn test_formatter_normalizes_tabs() {
        let messy = "fn f():   \n\treturn 1   \n\n\n\nprint(1)  ";
        let clean = format_source(messy);
        assert_eq!(clean, "fn f():\n    return 1\n\nprint(1)\n");
    }

    #[test]
    fn test_arabic_elif_synonym_wa_idha() {
        let src = "x = 2\nإذا x == 1:\n    x = 10\nوإذا x == 2:\n    x = 20\nوإلا:\n    x = 30\nx\n";
        let mut interp = Interpreter::new();
        let res = execute(src, &mut interp).unwrap();
        assert_eq!(res.format_display(), "20");
    }

    #[test]
    fn test_stdlib_math_and_typechecker() {
        let src = "a = abs(-7)\nb = sqrt(16)\nc = floor(3.9)\nd = ceil(3.1)\na + b + c + d\n";
        let mut interp = Interpreter::new();
        let res = execute(src, &mut interp).unwrap();
        assert_eq!(res.format_display(), "18");
    }

    #[test]
    fn test_short_circuit_and_or_values() {
        let src = "a = 0 and 42\nb = 5 and 42\nc = 0 or 99\nd = 7 or 99\n[a, b, c, d]\n";
        let mut interp = Interpreter::new();
        let res = execute(src, &mut interp).unwrap();
        assert_eq!(res.format_display(), "[0, 42, 99, 7]");
    }

    #[test]
    fn test_c_codegen_strict_c99_no_gnu_stmt_expr() {
        let src = "lst = [1, 2, 3]\nm = {\"a\": 1, \"b\": 2}\nx = 1 and 2\n";
        let tokens = Lexer::new(src).tokenize().unwrap();
        let stmts = Parser::new(tokens).parse().unwrap();
        let mut gen = CCodegen::new();
        let c = gen.generate(&stmts);
        assert!(!c.contains("({ "), "found GNU statement expression");
        assert!(c.contains("rn_list_of("));
        assert!(c.contains("rn_map_of("));
        assert!(c.contains("_rn_sc"));
    }

    #[test]
    fn test_c_codegen_arena_init_and_free() {
        let src = "print(\"مرحبا\")\n";
        let tokens = Lexer::new(src).tokenize().unwrap();
        let stmts = Parser::new(tokens).parse().unwrap();
        let mut gen = CCodegen::new();
        let c = gen.generate(&stmts);
        assert!(c.contains("rn_arena_init();"));
        assert!(c.contains("rn_arena_free();"));
    }

    #[test]
    fn test_translate_elif_to_english_and_contextual_types() {
        let ar = "متغير م: قاموس = {}\nإذا س == 1:\n    اطبع(1)\nوإذا س == 2:\n    اطبع(2)\n";
        let en = translate_source(ar, TargetLang::English);
        assert!(en.contains("elif "), "expected 'elif ', got: {}", en);
        assert!(!en.contains("وإذا"), "Arabic elif leaked into English output");
        assert!(en.contains(": map"), "expected contextual ': map'");
    }

    #[test]
    fn test_multiline_brackets_and_trailing_comma() {
        let src = "nums = [\n    1,\n    2,\n    3,\n]\nlen(nums)\n";
        let mut interp = Interpreter::new();
        let res = execute(src, &mut interp).unwrap();
        assert_eq!(res.format_display(), "3");
    }

    #[test]
    fn test_else_if_two_words_ar_and_en() {
        let src = "x = 3\nإذا x == 1:\n    x = 10\nوإلا إذا x == 3:\n    x = 30\nوإلا:\n    x = 0\nx\n";
        let mut interp = Interpreter::new();
        let res = execute(src, &mut interp).unwrap();
        assert_eq!(res.format_display(), "30");
    }

    #[test]
    fn test_formatter_preserves_tabs_in_strings() {
        let src = "fn f():\n\tmsg = \"a\tb\"\n\treturn msg\n";
        let clean = format_source(src);
        assert!(clean.contains("    msg = \"a\tb\""), "string tab should stay untouched: {}", clean);
    }

    #[test]
    fn test_extern_fn_codegen_and_typecheck() {
        let src = "extern fn add_c(a: num, b: num) -> num\nprint(add_c(3, 4))\n";
        let tokens = Lexer::new(src).tokenize().unwrap();
        let stmts = Parser::new(tokens).parse().unwrap();
        let mut tc = TypeChecker::new();
        assert!(tc.check_program(&stmts).is_ok());
        let mut cg = CCodegen::new();
        let c_code = cg.generate(&stmts);
        assert!(c_code.contains("extern double add_c(double, double);"));
        assert!(c_code.contains("rn_ffi_"));
    }

    #[test]
    fn test_nested_index_assign() {
        let src = "grid = [[1, 2], [3, 4]]\ngrid[0][1] = 99\ngrid[1][0]\n";
        let mut interp = Interpreter::new();
        let _ = execute(src, &mut interp).unwrap();
        let grid = execute("grid[0][1]", &mut interp).unwrap();
        assert_eq!(grid.format_display(), "99");
    }

    #[test]
    fn test_3d_physics_builtins() {
        let src = "a = vec3(1, 0, 0)\nb = vec3(0, 1, 0)\nc = cross3(a, b)\nc[2]\n";
        let mut interp = Interpreter::new();
        let res = execute(src, &mut interp).unwrap();
        assert_eq!(res.format_display(), "1");
        let d = execute("dist3(vec3(0, 0, 0), vec3(3, 4, 0))", &mut interp).unwrap();
        assert_eq!(d.format_display(), "5");
        let dt = execute("dot3(vec3(1, 2, 3), vec3(4, 5, 6))", &mut interp).unwrap();
        assert_eq!(dt.format_display(), "32");
    }
}
