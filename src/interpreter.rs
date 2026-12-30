use std::collections::{HashMap, HashSet};
use std::fs;
use std::io::{self, Write};
use std::process;
use std::path::{Path, PathBuf};

use crate::ast::{BinaryOp, Expr, Stmt, UnaryOp};
use crate::lexer::Lexer;
use crate::parser::Parser;

#[derive(Debug, Clone)]
pub enum Value {
    Number(f64),
    StringLit(String),
    Bool(bool),
    Null,
    List(Vec<Value>),
    Map(Vec<(String, Value)>),
    Function {
        name: String,
        params: Vec<String>,
        body: Vec<Stmt>,
    },
}

impl Value {
    pub fn is_truthy(&self) -> bool {
        match self {
            Value::Null => false,
            Value::Bool(b) => *b,
            Value::Number(n) => *n != 0.0,
            Value::StringLit(s) => !s.is_empty(),
            Value::List(items) => !items.is_empty(),
            Value::Map(entries) => !entries.is_empty(),
            Value::Function { .. } => true,
        }
    }

    pub fn format_display(&self) -> String {
        match self {
            Value::Number(n) => {
                if n.fract() == 0.0 && n.is_finite() {
                    format!("{}", *n as i64)
                } else {
                    format!("{}", n)
                }
            }
            Value::StringLit(s) => s.clone(),
            Value::Bool(b) => {
                if *b {
                    "true".to_string()
                } else {
                    "false".to_string()
                }
            }
            Value::Null => "null".to_string(),
            Value::List(items) => {
                let parts: Vec<String> = items.iter().map(|v| v.format_display()).collect();
                format!("[{}]", parts.join(", "))
            }
            Value::Map(entries) => {
                let parts: Vec<String> = entries
                    .iter()
                    .map(|(k, v)| format!("\"{}\": {}", k, v.format_display()))
                    .collect();
                format!("{{{}}}", parts.join(", "))
            }
            Value::Function { name, .. } => format!("<fn {}>", name),
        }
    }

    pub fn type_name(&self) -> &'static str {
        match self {
            Value::Number(_) => "number",
            Value::StringLit(_) => "string",
            Value::Bool(_) => "bool",
            Value::Null => "null",
            Value::List(_) => "list",
            Value::Map(_) => "map",
            Value::Function { .. } => "function",
        }
    }
}

enum Flow {
    None,
    Return(Value),
    Break,
    Continue,
}

pub struct Interpreter {
    scopes: Vec<HashMap<String, Value>>,
    base_dir: PathBuf,
    imported: HashSet<PathBuf>,
    extern_fns: HashSet<String>,
    rng_state: u64,
}

impl Interpreter {
    pub fn new() -> Self {
        let seed = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map(|d| d.as_nanos() as u64)
            .unwrap_or(0x9E37_79B9_7F4A_7C15);
        Self {
            scopes: vec![HashMap::new()],
            base_dir: PathBuf::from("."),
            imported: HashSet::new(),
            extern_fns: HashSet::new(),
            rng_state: if seed == 0 { 0x1234_5678_9ABC_DEF0 } else { seed },
        }
    }

    fn next_rand(&mut self) -> f64 {
        let mut x = self.rng_state;
        x ^= x << 13;
        x ^= x >> 7;
        x ^= x << 17;
        self.rng_state = x;
        ((x >> 11) as f64) / ((1u64 << 53) as f64)
    }

    fn as_vec3(v: &Value, name: &str, line: usize) -> Result<[f64; 3], String> {
        match v {
            Value::List(items) if items.len() == 3 => {
                let mut out = [0.0f64; 3];
                for i in 0..3 {
                    match items[i] {
                        Value::Number(n) => out[i] = n,
                        _ => return Err(format!("خطأ [سطر {}]: {} تتطلب متجهاً من 3 أرقام", line, name)),
                    }
                }
                Ok(out)
            }
            _ => Err(format!("خطأ [سطر {}]: {} تتطلب قائمة [x, y, z]", line, name)),
        }
    }

    pub fn set_base_dir(&mut self, dir: impl AsRef<Path>) {
        self.base_dir = dir.as_ref().to_path_buf();
    }

    pub fn exec_program(&mut self, stmts: &[Stmt]) -> Result<Value, String> {
        let mut last = Value::Null;
        for stmt in stmts {
            match self.exec_stmt(stmt, &mut last)? {
                Flow::None => {}
                Flow::Return(val) => return Ok(val),
                Flow::Break | Flow::Continue => {
                    return Err("خطأ تشغيل: break/continue خارج حلقة".to_string());
                }
            }
        }
        Ok(last)
    }

    fn exec_block(&mut self, stmts: &[Stmt]) -> Result<Flow, String> {
        let mut dummy = Value::Null;
        for stmt in stmts {
            match self.exec_stmt(stmt, &mut dummy)? {
                Flow::None => {}
                other => return Ok(other),
            }
        }
        Ok(Flow::None)
    }

    fn exec_stmt(&mut self, stmt: &Stmt, last: &mut Value) -> Result<Flow, String> {
        match stmt {
            Stmt::Import { path, line } => {
                let candidate = self.base_dir.join(path);
                let resolved = if candidate.exists() {
                    candidate
                } else {
                    PathBuf::from(path)
                };
                let canonical = fs::canonicalize(&resolved).unwrap_or(resolved.clone());
                if self.imported.contains(&canonical) {
                    return Ok(Flow::None);
                }
                self.imported.insert(canonical.clone());
                let src = fs::read_to_string(&resolved).map_err(|e| {
                    format!(
                        "خطأ استيراد [سطر {}]: تعذّر قراءة الوحدة '{}': {}",
                        line, path, e
                    )
                })?;
                let tokens = Lexer::new(&src).tokenize()?;
                let stmts = Parser::new(tokens).parse()?;
                let prev_dir = self.base_dir.clone();
                if let Some(parent) = resolved.parent() {
                    self.base_dir = parent.to_path_buf();
                }
                let res = self.exec_program(&stmts);
                self.base_dir = prev_dir;
                res?;
                Ok(Flow::None)
            }
            Stmt::Assign {
                name,
                type_ann: _,
                value,
                explicit_let,
                line: _,
            } => {
                let val = self.eval_expr(value)?;
                if *explicit_let {
                    self.define(name.clone(), val.clone());
                } else {
                    self.assign_or_define(name.clone(), val.clone());
                }
                *last = val;
                Ok(Flow::None)
            }
            Stmt::ExternFn { name, .. } => {
                self.extern_fns.insert(name.clone());
                Ok(Flow::None)
            }
            Stmt::IndexAssign {
                target,
                index,
                value,
                line,
            } => {
                let idx_val = self.eval_expr(index)?;
                let new_val = self.eval_expr(value)?;
                self.set_nested_index(target, idx_val, new_val.clone(), *line)?;
                *last = new_val;
                Ok(Flow::None)
            }
            Stmt::Expr { expr, line: _ } => {
                *last = self.eval_expr(expr)?;
                Ok(Flow::None)
            }
            Stmt::If {
                branches,
                else_body,
                line: _,
            } => {
                for (cond, body) in branches {
                    if self.eval_expr(cond)?.is_truthy() {
                        return self.exec_block(body);
                    }
                }
                if let Some(body) = else_body {
                    return self.exec_block(body);
                }
                Ok(Flow::None)
            }
            Stmt::While {
                cond,
                body,
                line: _,
            } => {
                while self.eval_expr(cond)?.is_truthy() {
                    match self.exec_block(body)? {
                        Flow::None | Flow::Continue => {}
                        Flow::Break => break,
                        Flow::Return(val) => return Ok(Flow::Return(val)),
                    }
                }
                Ok(Flow::None)
            }
            Stmt::For {
                var,
                iterable,
                body,
                line,
            } => {
                let iter_val = self.eval_expr(iterable)?;
                let items: Vec<Value> = match iter_val {
                    Value::List(xs) => xs,
                    Value::Map(entries) => {
                        entries.into_iter().map(|(k, _)| Value::StringLit(k)).collect()
                    }
                    Value::StringLit(s) => s.chars().map(|c| Value::StringLit(c.to_string())).collect(),
                    _ => {
                        return Err(format!(
                            "خطأ تشغيل [سطر {}]: حلقة for/لكل تتطلب مصفوفة أو قاموساً أو نصاً",
                            line
                        ));
                    }
                };
                for item in items {
                    self.assign_or_define(var.clone(), item);
                    match self.exec_block(body)? {
                        Flow::None | Flow::Continue => {}
                        Flow::Break => break,
                        Flow::Return(val) => return Ok(Flow::Return(val)),
                    }
                }
                Ok(Flow::None)
            }
            Stmt::Break { line: _ } => Ok(Flow::Break),
            Stmt::Continue { line: _ } => Ok(Flow::Continue),
            Stmt::FnDef {
                name,
                params,
                body,
                line: _,
            } => {
                let func = Value::Function {
                    name: name.clone(),
                    params: params.clone(),
                    body: body.clone(),
                };
                self.define(name.clone(), func);
                Ok(Flow::None)
            }
            Stmt::Return { value, line: _ } => {
                let val = match value {
                    Some(expr) => self.eval_expr(expr)?,
                    None => Value::Null,
                };
                Ok(Flow::Return(val))
            }
        }
    }

    fn eval_expr(&mut self, expr: &Expr) -> Result<Value, String> {
        match expr {
            Expr::Number(n) => Ok(Value::Number(*n)),
            Expr::StringLit(s) => Ok(Value::StringLit(s.clone())),
            Expr::Bool(b) => Ok(Value::Bool(*b)),
            Expr::Null => Ok(Value::Null),
            Expr::Ident(name) => self.get(name).ok_or_else(|| {
                format!(
                    "خطأ تشغيل: المتغير '{}' غير معرّف / Undefined variable '{}'",
                    name, name
                )
            }),
            Expr::List(elems) => {
                let mut vals = Vec::with_capacity(elems.len());
                for e in elems {
                    vals.push(self.eval_expr(e)?);
                }
                Ok(Value::List(vals))
            }
            Expr::Map(pairs) => {
                let mut entries: Vec<(String, Value)> = Vec::with_capacity(pairs.len());
                for (k_expr, v_expr) in pairs {
                    let k = self.eval_expr(k_expr)?.format_display();
                    let v = self.eval_expr(v_expr)?;
                    if let Some(pos) = entries.iter().position(|(ek, _)| ek == &k) {
                        entries[pos].1 = v;
                    } else {
                        entries.push((k, v));
                    }
                }
                Ok(Value::Map(entries))
            }
            Expr::Index {
                target,
                index,
                line,
            } => {
                let t = self.eval_expr(target)?;
                let idx_val = self.eval_expr(index)?;
                match t {
                    Value::List(items) => {
                        let idx = match idx_val {
                            Value::Number(n) if n >= 0.0 && n.is_finite() => n as usize,
                            _ => {
                                return Err(format!(
                                    "خطأ تشغيل [سطر {}]: فهرس المصفوفة يجب أن يكون رقماً غير سالب",
                                    line
                                ));
                            }
                        };
                        items.get(idx).cloned().ok_or_else(|| {
                            format!(
                                "خطأ تشغيل [سطر {}]: الفهرس {} خارج حدود المصفوفة (الطول {})",
                                line,
                                idx,
                                items.len()
                            )
                        })
                    }
                    Value::Map(entries) => {
                        let key = idx_val.format_display();
                        entries
                            .into_iter()
                            .find(|(k, _)| k == &key)
                            .map(|(_, v)| v)
                            .ok_or_else(|| {
                                format!(
                                    "خطأ تشغيل [سطر {}]: المفتاح '{}' غير موجود في القاموس",
                                    line, key
                                )
                            })
                    }
                    Value::StringLit(s) => {
                        let idx = match idx_val {
                            Value::Number(n) if n >= 0.0 && n.is_finite() => n as usize,
                            _ => {
                                return Err(format!(
                                    "خطأ تشغيل [سطر {}]: فهرس النص يجب أن يكون رقماً غير سالب",
                                    line
                                ));
                            }
                        };
                        s.chars()
                            .nth(idx)
                            .map(|c| Value::StringLit(c.to_string()))
                            .ok_or_else(|| format!("خطأ تشغيل [سطر {}]: الفهرس {} خارج حدود النص", line, idx))
                    }
                    _ => Err(format!(
                        "خطأ تشغيل [سطر {}]: لا يمكن الفهرسة إلا في مصفوفة أو قاموس أو نص",
                        line
                    )),
                }
            }
            Expr::Unary { op, right } => {
                let val = self.eval_expr(right)?;
                match op {
                    UnaryOp::Neg => match val {
                        Value::Number(n) => Ok(Value::Number(-n)),
                        _ => Err("خطأ تشغيل: لا يمكن عكس إشارة غير الرقم".to_string()),
                    },
                    UnaryOp::Not => Ok(Value::Bool(!val.is_truthy())),
                }
            }
            Expr::Binary { left, op, right } => {
                if *op == BinaryOp::And {
                    let l = self.eval_expr(left)?;
                    if !l.is_truthy() {
                        return Ok(l);
                    }
                    return self.eval_expr(right);
                }
                if *op == BinaryOp::Or {
                    let l = self.eval_expr(left)?;
                    if l.is_truthy() {
                        return Ok(l);
                    }
                    return self.eval_expr(right);
                }
                let l = self.eval_expr(left)?;
                let r = self.eval_expr(right)?;
                self.eval_binary(l, *op, r)
            }
            Expr::Call { callee, args, line } => {
                let mut evaluated_args = Vec::with_capacity(args.len());
                for arg in args {
                    evaluated_args.push(self.eval_expr(arg)?);
                }
                self.call_function(callee, evaluated_args, *line)
            }
        }
    }

    fn eval_binary(&self, l: Value, op: BinaryOp, r: Value) -> Result<Value, String> {
        match op {
            BinaryOp::Add => match (&l, &r) {
                (Value::Number(a), Value::Number(b)) => Ok(Value::Number(a + b)),
                (Value::StringLit(a), Value::StringLit(b)) => Ok(Value::StringLit(format!("{}{}", a, b))),
                (Value::StringLit(a), other) => Ok(Value::StringLit(format!("{}{}", a, other.format_display()))),
                (other, Value::StringLit(b)) => Ok(Value::StringLit(format!("{}{}", other.format_display(), b))),
                (Value::List(a), Value::List(b)) => {
                    let mut out = a.clone();
                    out.extend(b.clone());
                    Ok(Value::List(out))
                }
                _ => Err("خطأ تشغيل: أنواع غير متوافقة مع '+'".to_string()),
            },
            BinaryOp::Sub => match (l, r) {
                (Value::Number(a), Value::Number(b)) => Ok(Value::Number(a - b)),
                _ => Err("خطأ تشغيل: '-' تعمل مع الأرقام فقط".to_string()),
            },
            BinaryOp::Mul => match (l, r) {
                (Value::Number(a), Value::Number(b)) => Ok(Value::Number(a * b)),
                _ => Err("خطأ تشغيل: '*' تعمل مع الأرقام فقط".to_string()),
            },
            BinaryOp::Div => match (l, r) {
                (Value::Number(a), Value::Number(b)) => {
                    if b == 0.0 {
                        Err("خطأ تشغيل: لا يمكن القسمة على صفر".to_string())
                    } else {
                        Ok(Value::Number(a / b))
                    }
                }
                _ => Err("خطأ تشغيل: '/' تعمل مع الأرقام فقط".to_string()),
            },
            BinaryOp::Mod => match (l, r) {
                (Value::Number(a), Value::Number(b)) => {
                    if b == 0.0 {
                        Err("خطأ تشغيل: لا يمكن حساب باقي القسمة على صفر".to_string())
                    } else {
                        Ok(Value::Number(a % b))
                    }
                }
                _ => Err("خطأ تشغيل: '%' تعمل مع الأرقام فقط".to_string()),
            },
            BinaryOp::Eq => Ok(Value::Bool(values_equal(&l, &r))),
            BinaryOp::NotEq => Ok(Value::Bool(!values_equal(&l, &r))),
            BinaryOp::Lt => match (l, r) {
                (Value::Number(a), Value::Number(b)) => Ok(Value::Bool(a < b)),
                (Value::StringLit(a), Value::StringLit(b)) => Ok(Value::Bool(a < b)),
                _ => Err("خطأ تشغيل: '<' تتطلب مقارنة نوعين متماثلين".to_string()),
            },
            BinaryOp::LtEq => match (l, r) {
                (Value::Number(a), Value::Number(b)) => Ok(Value::Bool(a <= b)),
                (Value::StringLit(a), Value::StringLit(b)) => Ok(Value::Bool(a <= b)),
                _ => Err("خطأ تشغيل: '<=' تتطلب مقارنة نوعين متماثلين".to_string()),
            },
            BinaryOp::Gt => match (l, r) {
                (Value::Number(a), Value::Number(b)) => Ok(Value::Bool(a > b)),
                (Value::StringLit(a), Value::StringLit(b)) => Ok(Value::Bool(a > b)),
                _ => Err("خطأ تشغيل: '>' تتطلب مقارنة نوعين متماثلين".to_string()),
            },
            BinaryOp::GtEq => match (l, r) {
                (Value::Number(a), Value::Number(b)) => Ok(Value::Bool(a >= b)),
                (Value::StringLit(a), Value::StringLit(b)) => Ok(Value::Bool(a >= b)),
                _ => Err("خطأ تشغيل: '>=' تتطلب مقارنة نوعين متماثلين".to_string()),
            },
            BinaryOp::And | BinaryOp::Or => unreachable!(),
        }
    }

    fn call_function(&mut self, name: &str, args: Vec<Value>, line: usize) -> Result<Value, String> {
        match name {
            "print" | "اطبع" => {
                let parts: Vec<String> = args.iter().map(|v| v.format_display()).collect();
                println!("{}", parts.join(" "));
                return Ok(Value::Null);
            }
            "len" | "طول" => {
                if args.len() != 1 {
                    return Err(format!("خطأ [سطر {}]: len/طول تتوقع وسيطة واحدة", line));
                }
                return match &args[0] {
                    Value::StringLit(s) => Ok(Value::Number(s.chars().count() as f64)),
                    Value::List(items) => Ok(Value::Number(items.len() as f64)),
                    Value::Map(entries) => Ok(Value::Number(entries.len() as f64)),
                    _ => Err(format!("خطأ [سطر {}]: len/طول تعمل مع النصوص والمصفوفات والقواميس", line)),
                };
            }
            "keys" | "مفاتيح" => {
                if args.len() != 1 {
                    return Err(format!("خطأ [سطر {}]: keys/مفاتيح تتوقع قاموساً واحداً", line));
                }
                return match &args[0] {
                    Value::Map(entries) => Ok(Value::List(
                        entries.iter().map(|(k, _)| Value::StringLit(k.clone())).collect(),
                    )),
                    _ => Err(format!("خطأ [سطر {}]: keys/مفاتيح تتوقع قاموساً", line)),
                };
            }
            "push" | "أضف" | "اضف" => {
                if args.len() != 2 {
                    return Err(format!("خطأ [سطر {}]: push/أضف تتوقع مصفوفة وقيمة", line));
                }
                let mut list = match &args[0] {
                    Value::List(items) => items.clone(),
                    _ => return Err(format!("خطأ [سطر {}]: الوسيطة الأولى يجب أن تكون مصفوفة", line)),
                };
                list.push(args[1].clone());
                return Ok(Value::List(list));
            }
            "str" | "نص" => {
                if args.len() != 1 {
                    return Err(format!("خطأ [سطر {}]: str/نص تتوقع وسيطة واحدة", line));
                }
                return Ok(Value::StringLit(args[0].format_display()));
            }
            "num" | "رقم" => {
                if args.len() != 1 {
                    return Err(format!("خطأ [سطر {}]: num/رقم تتوقع وسيطة واحدة", line));
                }
                return match &args[0] {
                    Value::Number(n) => Ok(Value::Number(*n)),
                    Value::StringLit(s) => s
                        .trim()
                        .parse::<f64>()
                        .map(Value::Number)
                        .map_err(|_| format!("خطأ [سطر {}]: تعذّر تحويل '{}' إلى رقم", line, s)),
                    _ => Err(format!("خطأ [سطر {}]: لا يمكن تحويل هذا النوع إلى رقم", line)),
                };
            }
            "type" | "نوع" => {
                if args.len() != 1 {
                    return Err(format!("خطأ [سطر {}]: type/نوع تتوقع وسيطة واحدة", line));
                }
                return Ok(Value::StringLit(args[0].type_name().to_string()));
            }
            "input" | "ادخل" | "أدخل" => {
                if args.len() > 1 {
                    return Err(format!("خطأ [سطر {}]: input/ادخل تتوقع 0 أو 1 وسيطة", line));
                }
                if let Some(prompt) = args.first() {
                    print!("{}", prompt.format_display());
                    let _ = io::stdout().flush();
                }
                let mut buf = String::new();
                io::stdin()
                    .read_line(&mut buf)
                    .map_err(|e| format!("خطأ قراءة الإدخال [سطر {}]: {}", line, e))?;
                let trimmed = buf.trim_end_matches(&['\r', '\n'][..]).to_string();
                return Ok(Value::StringLit(trimmed));
            }
            "read_file" | "اقرأ_ملف" | "اقرا_ملف" => {
                if args.len() != 1 {
                    return Err(format!("خطأ [سطر {}]: read_file/اقرأ_ملف تتوقع مسار ملف واحد", line));
                }
                let p = match &args[0] {
                    Value::StringLit(s) => s,
                    _ => return Err(format!("خطأ [سطر {}]: مسار الملف يجب أن يكون نصاً", line)),
                };
                let content = fs::read_to_string(p)
                    .map_err(|e| format!("خطأ قراءة الملف '{}' [سطر {}]: {}", p, line, e))?;
                return Ok(Value::StringLit(content));
            }
            "write_file" | "اكتب_ملف" => {
                if args.len() != 2 {
                    return Err(format!("خطأ [سطر {}]: write_file/اكتب_ملف تتوقع وسيطتين (مسار، محتوى)", line));
                }
                let p = match &args[0] {
                    Value::StringLit(s) => s,
                    _ => return Err(format!("خطأ [سطر {}]: مسار الملف يجب أن يكون نصاً", line)),
                };
                let data = args[1].format_display();
                fs::write(p, data)
                    .map_err(|e| format!("خطأ كتابة الملف '{}' [سطر {}]: {}", p, line, e))?;
                return Ok(Value::Bool(true));
            }
            "abs" | "مطلق" => {
                if args.len() != 1 {
                    return Err(format!("خطأ [سطر {}]: abs/مطلق تتوقع رقماً واحداً", line));
                }
                return match &args[0] {
                    Value::Number(n) => Ok(Value::Number(n.abs())),
                    _ => Err(format!("خطأ [سطر {}]: abs/مطلق تتطلب رقماً", line)),
                };
            }
            "sqrt" | "جذر" => {
                if args.len() != 1 {
                    return Err(format!("خطأ [سطر {}]: sqrt/جذر تتوقع رقماً واحداً", line));
                }
                return match &args[0] {
                    Value::Number(n) if *n >= 0.0 => Ok(Value::Number(n.sqrt())),
                    Value::Number(_) => Err(format!("خطأ [سطر {}]: لا يمكن حساب جذر رقم سالب", line)),
                    _ => Err(format!("خطأ [سطر {}]: sqrt/جذر تتطلب رقماً", line)),
                };
            }
            "floor" | "أرضية" | "ارضية" => {
                if args.len() != 1 {
                    return Err(format!("خطأ [سطر {}]: floor/أرضية تتوقع رقماً واحداً", line));
                }
                return match &args[0] {
                    Value::Number(n) => Ok(Value::Number(n.floor())),
                    _ => Err(format!("خطأ [سطر {}]: floor/أرضية تتطلب رقماً", line)),
                };
            }
            "ceil" | "سقف" => {
                if args.len() != 1 {
                    return Err(format!("خطأ [سطر {}]: ceil/سقف تتوقع رقماً واحداً", line));
                }
                return match &args[0] {
                    Value::Number(n) => Ok(Value::Number(n.ceil())),
                    _ => Err(format!("خطأ [سطر {}]: ceil/سقف تتطلب رقماً", line)),
                };
            }
            "sin" | "جا" => {
                if args.len() != 1 { return Err(format!("خطأ [سطر {}]: '{}' تتوقع وسيطة رقمية واحدة", line, name)); }
                return match &args[0] { Value::Number(n) => Ok(Value::Number(n.sin())), _ => Err(format!("خطأ [سطر {}]: '{}' تتطلب رقماً", line, name)) };
            }
            "cos" | "جتا" => {
                if args.len() != 1 { return Err(format!("خطأ [سطر {}]: '{}' تتوقع وسيطة رقمية واحدة", line, name)); }
                return match &args[0] { Value::Number(n) => Ok(Value::Number(n.cos())), _ => Err(format!("خطأ [سطر {}]: '{}' تتطلب رقماً", line, name)) };
            }
            "tan" | "ظا" => {
                if args.len() != 1 { return Err(format!("خطأ [سطر {}]: '{}' تتوقع وسيطة رقمية واحدة", line, name)); }
                return match &args[0] { Value::Number(n) => Ok(Value::Number(n.tan())), _ => Err(format!("خطأ [سطر {}]: '{}' تتطلب رقماً", line, name)) };
            }
            "atan2" | "ظا_عكسي" => {
                if args.len() != 2 { return Err(format!("خطأ [سطر {}]: '{}' تتوقع وسيطتين", line, name)); }
                return match (&args[0], &args[1]) { (Value::Number(y), Value::Number(x)) => Ok(Value::Number(y.atan2(*x))), _ => Err(format!("خطأ [سطر {}]: '{}' تتطلب رقمين", line, name)) };
            }
            "pow" | "أس" | "اس" => {
                if args.len() != 2 { return Err(format!("خطأ [سطر {}]: '{}' تتوقع وسيطتين", line, name)); }
                return match (&args[0], &args[1]) { (Value::Number(a), Value::Number(b)) => Ok(Value::Number(a.powf(*b))), _ => Err(format!("خطأ [سطر {}]: '{}' تتطلب رقمين", line, name)) };
            }
            "min" | "أدنى" | "ادنى" => {
                if args.len() != 2 { return Err(format!("خطأ [سطر {}]: '{}' تتوقع وسيطتين", line, name)); }
                return match (&args[0], &args[1]) { (Value::Number(a), Value::Number(b)) => Ok(Value::Number(a.min(*b))), _ => Err(format!("خطأ [سطر {}]: '{}' تتطلب رقمين", line, name)) };
            }
            "max" | "أقصى" | "اقصى" => {
                if args.len() != 2 { return Err(format!("خطأ [سطر {}]: '{}' تتوقع وسيطتين", line, name)); }
                return match (&args[0], &args[1]) { (Value::Number(a), Value::Number(b)) => Ok(Value::Number(a.max(*b))), _ => Err(format!("خطأ [سطر {}]: '{}' تتطلب رقمين", line, name)) };
            }
            "clamp" | "حصر" => {
                if args.len() != 3 { return Err(format!("خطأ [سطر {}]: '{}' تتوقع 3 وسائط (x, lo, hi)", line, name)); }
                return match (&args[0], &args[1], &args[2]) {
                    (Value::Number(x), Value::Number(lo), Value::Number(hi)) => Ok(Value::Number(x.max(*lo).min(*hi))),
                    _ => Err(format!("خطأ [سطر {}]: '{}' تتطلب 3 أرقام", line, name)),
                };
            }
            "lerp" | "مزج" => {
                if args.len() != 3 { return Err(format!("خطأ [سطر {}]: '{}' تتوقع 3 وسائط (a, b, t)", line, name)); }
                return match (&args[0], &args[1], &args[2]) {
                    (Value::Number(a), Value::Number(b), Value::Number(t)) => Ok(Value::Number(a + (b - a) * t)),
                    _ => Err(format!("خطأ [سطر {}]: '{}' تتطلب 3 أرقام", line, name)),
                };
            }
            "rand" | "عشوائي" => {
                return Ok(Value::Number(self.next_rand()));
            }
            "time_ms" | "الوقت_مللي" => {
                let ms = std::time::SystemTime::now()
                    .duration_since(std::time::UNIX_EPOCH)
                    .map(|d| d.as_secs_f64() * 1000.0)
                    .unwrap_or(0.0);
                return Ok(Value::Number(ms));
            }
            "vec3" | "متجه3" => {
                if args.len() != 3 { return Err(format!("خطأ [سطر {}]: vec3/متجه3 تتوقع 3 أرقام", line)); }
                return match (&args[0], &args[1], &args[2]) {
                    (Value::Number(x), Value::Number(y), Value::Number(z)) => Ok(Value::List(vec![Value::Number(*x), Value::Number(*y), Value::Number(*z)])),
                    _ => Err(format!("خطأ [سطر {}]: vec3/متجه3 تتطلب 3 أرقام", line)),
                };
            }
            "dot3" | "ضرب_نقطي3" => {
                if args.len() != 2 { return Err(format!("خطأ [سطر {}]: dot3/ضرب_نقطي3 تتوقع متجهين", line)); }
                let a = Self::as_vec3(&args[0], name, line)?;
                let b = Self::as_vec3(&args[1], name, line)?;
                return Ok(Value::Number(a[0] * b[0] + a[1] * b[1] + a[2] * b[2]));
            }
            "cross3" | "ضرب_اتجاهي3" => {
                if args.len() != 2 { return Err(format!("خطأ [سطر {}]: cross3/ضرب_اتجاهي3 تتوقع متجهين", line)); }
                let a = Self::as_vec3(&args[0], name, line)?;
                let b = Self::as_vec3(&args[1], name, line)?;
                return Ok(Value::List(vec![
                    Value::Number(a[1] * b[2] - a[2] * b[1]),
                    Value::Number(a[2] * b[0] - a[0] * b[2]),
                    Value::Number(a[0] * b[1] - a[1] * b[0]),
                ]));
            }
            "norm3" | "تطبيع3" => {
                if args.len() != 1 { return Err(format!("خطأ [سطر {}]: norm3/تطبيع3 تتوقع متجهاً واحداً", line)); }
                let a = Self::as_vec3(&args[0], name, line)?;
                let mag = (a[0] * a[0] + a[1] * a[1] + a[2] * a[2]).sqrt();
                if mag == 0.0 {
                    return Ok(Value::List(vec![Value::Number(0.0), Value::Number(0.0), Value::Number(0.0)]));
                }
                return Ok(Value::List(vec![Value::Number(a[0] / mag), Value::Number(a[1] / mag), Value::Number(a[2] / mag)]));
            }
            "dist3" | "مسافة3" => {
                if args.len() != 2 { return Err(format!("خطأ [سطر {}]: dist3/مسافة3 تتوقع متجهين", line)); }
                let a = Self::as_vec3(&args[0], name, line)?;
                let b = Self::as_vec3(&args[1], name, line)?;
                let dx = a[0] - b[0];
                let dy = a[1] - b[1];
                let dz = a[2] - b[2];
                return Ok(Value::Number((dx * dx + dy * dy + dz * dz).sqrt()));
            }
            "exit" | "خروج" => {
                let code = match args.first() {
                    Some(Value::Number(n)) => *n as i32,
                    None => 0,
                    Some(_) => return Err(format!("خطأ [سطر {}]: رمز الخروج يجب أن يكون رقماً", line)),
                };
                process::exit(code);
            }
            _ => {}
        }

        if self.extern_fns.contains(name) {
            return Err(format!(
                "خطأ تشغيل [سطر {}]: الدالة الخارجية '{}' تتطلب الربط الأصلي مع C عبر: renad build <file.rn> -l<lib> أو --c <helper.c>",
                line, name
            ));
        }

        let func = self.get(name).ok_or_else(|| {
            format!("خطأ تشغيل [سطر {}]: الدالة '{}' غير معرّفة", line, name)
        })?;

        match func {
            Value::Function {
                name: fn_name,
                params,
                body,
            } => {
                if args.len() != params.len() {
                    return Err(format!(
                        "خطأ تشغيل [سطر {}]: الدالة '{}' تتوقع {} وسائط، أُرسلت {}",
                        line,
                        fn_name,
                        params.len(),
                        args.len()
                    ));
                }
                let mut local = HashMap::new();
                for (p, v) in params.iter().zip(args.into_iter()) {
                    local.insert(p.clone(), v);
                }
                self.scopes.push(local);
                let result = self.exec_block(&body);
                self.scopes.pop();
                match result? {
                    Flow::Return(v) => Ok(v),
                    Flow::None => Ok(Value::Null),
                    Flow::Break | Flow::Continue => {
                        Err(format!("خطأ تشغيل [سطر {}]: break/continue خارج حلقة", line))
                    }
                }
            }
            _ => Err(format!("خطأ تشغيل [سطر {}]: '{}' ليس دالة", line, name)),
        }
    }

    fn set_nested_index(&mut self, target: &Expr, idx_val: Value, val: Value, line: usize) -> Result<(), String> {
        let mut chain = Vec::new();
        let mut cur = target;
        while let Expr::Index { target: inner, index, .. } = cur {
            chain.push(index);
            cur = inner;
        }
        let root_name = match cur {
            Expr::Ident(name) => name.clone(),
            _ => return Err(format!("خطأ تشغيل [سطر {}]: هدف الإسناد المتداخل يجب أن يبدأ باسم متغير", line)),
        };
        chain.reverse();
        let mut indices = Vec::new();
        for idx_expr in chain {
            indices.push(self.eval_expr(idx_expr)?);
        }
        indices.push(idx_val);

        for scope in self.scopes.iter_mut().rev() {
            if let Some(root_val) = scope.get_mut(&root_name) {
                return Self::assign_chain(root_val, &indices, val, line, &root_name);
            }
        }
        Err(format!("خطأ تشغيل [سطر {}]: المتغير '{}' غير معرّف", line, root_name))
    }

    fn assign_chain(slot: &mut Value, indices: &[Value], val: Value, line: usize, root_name: &str) -> Result<(), String> {
        if indices.len() == 1 {
            let idx_val = &indices[0];
            return match slot {
                Value::List(items) => {
                    let idx = match idx_val {
                        Value::Number(n) if *n >= 0.0 && n.fract() == 0.0 => *n as usize,
                        _ => return Err(format!("خطأ تشغيل [سطر {}]: فهرس المصفوفة يجب أن يكون عدداً صحيحاً غير سالب", line)),
                    };
                    if idx >= items.len() {
                        Err(format!("خطأ تشغيل [سطر {}]: الفهرس {} خارج حدود المصفوفة (الطول {})", line, idx, items.len()))
                    } else {
                        items[idx] = val;
                        Ok(())
                    }
                }
                Value::Map(entries) => {
                    let key = idx_val.format_display();
                    if let Some(pos) = entries.iter().position(|(k, _)| k == &key) {
                        entries[pos].1 = val;
                    } else {
                        entries.push((key, val));
                    }
                    Ok(())
                }
                _ => Err(format!("خطأ تشغيل [سطر {}]: '{}' ليس مصفوفة أو قاموساً", line, root_name)),
            };
        }
        let head = &indices[0];
        let rest = &indices[1..];
        match slot {
            Value::List(items) => {
                let idx = match head {
                    Value::Number(n) if *n >= 0.0 && n.fract() == 0.0 => *n as usize,
                    _ => return Err(format!("خطأ تشغيل [سطر {}]: فهرس المصفوفة يجب أن يكون عدداً صحيحاً غير سالب", line)),
                };
                if idx >= items.len() {
                    Err(format!("خطأ تشغيل [سطر {}]: الفهرس {} خارج حدود المصفوفة (الطول {})", line, idx, items.len()))
                } else {
                    Self::assign_chain(&mut items[idx], rest, val, line, root_name)
                }
            }
            Value::Map(entries) => {
                let key = head.format_display();
                if let Some(pos) = entries.iter().position(|(k, _)| k == &key) {
                    Self::assign_chain(&mut entries[pos].1, rest, val, line, root_name)
                } else {
                    Err(format!("خطأ تشغيل [سطر {}]: المفتاح '{}' غير موجود في القاموس المتداخل", line, key))
                }
            }
            _ => Err(format!("خطأ تشغيل [سطر {}]: '{}' ليس مصفوفة أو قاموساً", line, root_name)),
        }
    }

    #[allow(dead_code)]
    fn set_index(
        &mut self,
        target: &str,
        idx_val: Value,
        val: Value,
        line: usize,
    ) -> Result<(), String> {
        for scope in self.scopes.iter_mut().rev() {
            if let Some(entry) = scope.get_mut(target) {
                return match entry {
                    Value::List(items) => {
                        let idx = match idx_val {
                            Value::Number(n) if n >= 0.0 && n.is_finite() => n as usize,
                            _ => {
                                return Err(format!(
                                    "خطأ تشغيل [سطر {}]: فهرس المصفوفة يجب أن يكون رقماً غير سالب",
                                    line
                                ));
                            }
                        };
                        if idx >= items.len() {
                            Err(format!(
                                "خطأ تشغيل [سطر {}]: الفهرس {} خارج حدود المصفوفة (الطول {})",
                                line,
                                idx,
                                items.len()
                            ))
                        } else {
                            items[idx] = val;
                            Ok(())
                        }
                    }
                    Value::Map(entries) => {
                        let key = idx_val.format_display();
                        if let Some(pos) = entries.iter().position(|(k, _)| k == &key) {
                            entries[pos].1 = val;
                        } else {
                            entries.push((key, val));
                        }
                        Ok(())
                    }
                    _ => Err(format!(
                        "خطأ تشغيل [سطر {}]: المتغير '{}' ليس مصفوفة أو قاموساً",
                        line, target
                    )),
                };
            }
        }
        Err(format!("خطأ تشغيل [سطر {}]: المتغير '{}' غير معرّف", line, target))
    }

    fn define(&mut self, name: String, value: Value) {
        if let Some(scope) = self.scopes.last_mut() {
            scope.insert(name, value);
        }
    }

    fn assign_or_define(&mut self, name: String, value: Value) {
        for scope in self.scopes.iter_mut().rev() {
            if scope.contains_key(&name) {
                scope.insert(name, value);
                return;
            }
        }
        self.define(name, value);
    }

    fn get(&self, name: &str) -> Option<Value> {
        for scope in self.scopes.iter().rev() {
            if let Some(val) = scope.get(name) {
                return Some(val.clone());
            }
        }
        None
    }
}

fn values_equal(a: &Value, b: &Value) -> bool {
    match (a, b) {
        (Value::Null, Value::Null) => true,
        (Value::Bool(x), Value::Bool(y)) => x == y,
        (Value::Number(x), Value::Number(y)) => (x - y).abs() < 1e-12,
        (Value::StringLit(x), Value::StringLit(y)) => x == y,
        (Value::List(x), Value::List(y)) => {
            x.len() == y.len() && x.iter().zip(y.iter()).all(|(a, b)| values_equal(a, b))
        }
        (Value::Map(x), Value::Map(y)) => {
            x.len() == y.len()
                && x.iter()
                    .all(|(kx, vx)| y.iter().any(|(ky, vy)| ky == kx && values_equal(vx, vy)))
        }
        _ => false,
    }
}
