use std::collections::HashMap;

use crate::ast::{BinaryOp, Expr, Stmt, UnaryOp};

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Ty {
    Num,
    Str,
    Bool,
    Null,
    List,
    Map,
    Any,
}

impl Ty {
    pub fn from_annotation(name: &str) -> Result<Self, String> {
        match name {
            "num" | "int" | "float" | "number" | "رقم" => Ok(Ty::Num),
            "str" | "string" | "نص" => Ok(Ty::Str),
            "bool" | "boolean" | "منطقي" => Ok(Ty::Bool),
            "list" | "array" | "مصفوفة" => Ok(Ty::List),
            "map" | "dict" | "object" | "قاموس" => Ok(Ty::Map),
            "null" | "فارغ" => Ok(Ty::Null),
            "any" | "أي" | "اي" => Ok(Ty::Any),
            other => Err(format!(
                "خطأ نوع: نوع غير معروف '{}' (المعروفة: num, str, bool, list, map, null, any)",
                other
            )),
        }
    }

    pub fn display_name(&self) -> &'static str {
        match self {
            Ty::Num => "num",
            Ty::Str => "str",
            Ty::Bool => "bool",
            Ty::Null => "null",
            Ty::List => "list",
            Ty::Map => "map",
            Ty::Any => "any",
        }
    }

    pub fn is_compatible_with(&self, actual: &Ty) -> bool {
        *self == Ty::Any || *actual == Ty::Any || self == actual
    }
}

#[derive(Debug, Clone)]
pub struct TypeError {
    pub line: usize,
    pub message: String,
}

pub struct TypeChecker {
    scopes: Vec<HashMap<String, Ty>>,
    fn_arities: HashMap<String, usize>,
    loop_depth: usize,
    errors: Vec<TypeError>,
}

impl TypeChecker {
    pub fn new() -> Self {
        Self {
            scopes: vec![HashMap::new()],
            fn_arities: HashMap::new(),
            loop_depth: 0,
            errors: Vec::new(),
        }
    }

    pub fn check_program(&mut self, stmts: &[Stmt]) -> Result<(), Vec<TypeError>> {
        // Pass 1: register user-defined and extern function arities
        for stmt in stmts {
            match stmt {
                Stmt::FnDef { name, params, .. } => {
                    self.fn_arities.insert(name.clone(), params.len());
                }
                Stmt::ExternFn { name, params, .. } => {
                    self.fn_arities.insert(name.clone(), params.len());
                }
                _ => {}
            }
        }

        // Pass 2: check all statements
        for stmt in stmts {
            self.check_stmt(stmt);
        }

        if self.errors.is_empty() {
            Ok(())
        } else {
            Err(self.errors.clone())
        }
    }

    fn err(&mut self, line: usize, message: impl Into<String>) {
        self.errors.push(TypeError {
            line,
            message: message.into(),
        });
    }

    fn check_stmt(&mut self, stmt: &Stmt) {
        match stmt {
            Stmt::Import { .. } | Stmt::ExternFn { .. } => {}
            Stmt::Assign {
                name,
                type_ann,
                value,
                explicit_let,
                line,
            } => {
                let actual = self.infer_expr(value, *line);
                if let Some(ann) = type_ann {
                    match Ty::from_annotation(ann) {
                        Ok(expected) => {
                            if !expected.is_compatible_with(&actual) {
                                self.err(
                                    *line,
                                    format!(
                                        "عدم تطابق نوع المتغير '{}': المتوقع '{}' لكن القيمة من نوع '{}'",
                                        name,
                                        expected.display_name(),
                                        actual.display_name()
                                    ),
                                );
                            }
                            self.set_var(name.clone(), expected, *explicit_let);
                        }
                        Err(msg) => {
                            self.err(*line, msg);
                            self.set_var(name.clone(), actual, *explicit_let);
                        }
                    }
                } else {
                    if !*explicit_let {
                        if let Some(existing) = self.lookup_var(name) {
                            if existing != Ty::Any && actual != Ty::Any && existing != actual {
                                self.err(
                                    *line,
                                    format!(
                                        "تغيير نوع المتغير '{}' غير متوافق: كان '{}' وأُسنِد إليه '{}'",
                                        name,
                                        existing.display_name(),
                                        actual.display_name()
                                    ),
                                );
                            }
                        }
                    }
                    self.set_var(name.clone(), actual, *explicit_let);
                }
            }
            Stmt::IndexAssign {
                target,
                index,
                value,
                line,
            } => {
                let target_ty = self.infer_expr(target, *line);
                let idx_ty = self.infer_expr(index, *line);
                let _ = self.infer_expr(value, *line);
                match target_ty {
                    Ty::List => {
                        if !Ty::Num.is_compatible_with(&idx_ty) {
                            self.err(
                                *line,
                                format!(
                                    "فهرس المصفوفة يجب أن يكون رقمياً (num)، وُجد '{}'",
                                    idx_ty.display_name()
                                ),
                            );
                        }
                    }
                    Ty::Map | Ty::Any => {}
                    other => {
                        self.err(
                            *line,
                            format!(
                                "لا يمكن التعديل بالفهرس على تعبير من نوع '{}'",
                                other.display_name()
                            ),
                        );
                    }
                }
            }
            Stmt::Expr { expr, line } => {
                let _ = self.infer_expr(expr, *line);
            }
            Stmt::If {
                branches,
                else_body,
                line,
            } => {
                for (cond, body) in branches {
                    let _ = self.infer_expr(cond, *line);
                    for s in body {
                        self.check_stmt(s);
                    }
                }
                if let Some(body) = else_body {
                    for s in body {
                        self.check_stmt(s);
                    }
                }
            }
            Stmt::While { cond, body, line } => {
                let _ = self.infer_expr(cond, *line);
                self.loop_depth += 1;
                for s in body {
                    self.check_stmt(s);
                }
                self.loop_depth -= 1;
            }
            Stmt::For {
                var,
                iterable,
                body,
                line,
            } => {
                let iter_ty = self.infer_expr(iterable, *line);
                let elem_ty = match iter_ty {
                    Ty::List | Ty::Any => Ty::Any,
                    Ty::Map | Ty::Str => Ty::Str,
                    other => {
                        self.err(
                            *line,
                            format!(
                                "لا يمكن التكرار بحلقة for/لكل على نوع '{}'",
                                other.display_name()
                            ),
                        );
                        Ty::Any
                    }
                };
                self.set_var(var.clone(), elem_ty, false);
                self.loop_depth += 1;
                for s in body {
                    self.check_stmt(s);
                }
                self.loop_depth -= 1;
            }
            Stmt::Break { line } => {
                if self.loop_depth == 0 {
                    self.err(*line, "الأمر break/توقف لا يُستخدم إلا داخل حلقة");
                }
            }
            Stmt::Continue { line } => {
                if self.loop_depth == 0 {
                    self.err(*line, "الأمر continue/تابع لا يُستخدم إلا داخل حلقة");
                }
            }
            Stmt::FnDef {
                name: _,
                params,
                body,
                line: _,
            } => {
                let mut local = HashMap::new();
                for p in params {
                    local.insert(p.clone(), Ty::Any);
                }
                self.scopes.push(local);
                let saved_loop = self.loop_depth;
                self.loop_depth = 0;
                for s in body {
                    self.check_stmt(s);
                }
                self.loop_depth = saved_loop;
                self.scopes.pop();
            }
            Stmt::Return { value, line } => {
                if let Some(expr) = value {
                    let _ = self.infer_expr(expr, *line);
                }
            }
        }
    }

    fn infer_expr(&mut self, expr: &Expr, line: usize) -> Ty {
        match expr {
            Expr::Number(_) => Ty::Num,
            Expr::StringLit(_) => Ty::Str,
            Expr::Bool(_) => Ty::Bool,
            Expr::Null => Ty::Null,
            Expr::Ident(name) => self.lookup_var(name).unwrap_or(Ty::Any),
            Expr::List(elems) => {
                for e in elems {
                    let _ = self.infer_expr(e, line);
                }
                Ty::List
            }
            Expr::Map(pairs) => {
                for (k, v) in pairs {
                    let _ = self.infer_expr(k, line);
                    let _ = self.infer_expr(v, line);
                }
                Ty::Map
            }
            Expr::Index {
                target,
                index,
                line: idx_line,
            } => {
                let t_ty = self.infer_expr(target, *idx_line);
                let i_ty = self.infer_expr(index, *idx_line);
                match t_ty {
                    Ty::List => {
                        if !Ty::Num.is_compatible_with(&i_ty) {
                            self.err(
                                *idx_line,
                                format!("فهرس المصفوفة يجب أن يكون رقمياً، وُجد '{}'", i_ty.display_name()),
                            );
                        }
                        Ty::Any
                    }
                    Ty::Str => {
                        if !Ty::Num.is_compatible_with(&i_ty) {
                            self.err(
                                *idx_line,
                                format!("فهرس النص يجب أن يكون رقمياً، وُجد '{}'", i_ty.display_name()),
                            );
                        }
                        Ty::Str
                    }
                    Ty::Map | Ty::Any => Ty::Any,
                    other => {
                        self.err(
                            *idx_line,
                            format!("لا يمكن الفهرسة داخل قيمة من نوع '{}'", other.display_name()),
                        );
                        Ty::Any
                    }
                }
            }
            Expr::Unary { op, right } => {
                let r = self.infer_expr(right, line);
                match op {
                    UnaryOp::Neg => {
                        if !Ty::Num.is_compatible_with(&r) {
                            self.err(
                                line,
                                format!("العامل '-' يتطلب رقماً، وُجد '{}'", r.display_name()),
                            );
                        }
                        Ty::Num
                    }
                    UnaryOp::Not => Ty::Bool,
                }
            }
            Expr::Binary { left, op, right } => {
                let l = self.infer_expr(left, line);
                let r = self.infer_expr(right, line);
                match op {
                    BinaryOp::Add => match (&l, &r) {
                        (Ty::Num, Ty::Num) => Ty::Num,
                        (Ty::Str, _) | (_, Ty::Str) => Ty::Str,
                        (Ty::List, Ty::List) => Ty::List,
                        (Ty::Any, _) | (_, Ty::Any) => Ty::Any,
                        _ => {
                            self.err(
                                line,
                                format!(
                                    "لا يمكن جمع نوع '{}' مع نوع '{}'",
                                    l.display_name(),
                                    r.display_name()
                                ),
                            );
                            Ty::Any
                        }
                    },
                    BinaryOp::Sub | BinaryOp::Mul | BinaryOp::Div | BinaryOp::Mod => {
                        if !Ty::Num.is_compatible_with(&l) || !Ty::Num.is_compatible_with(&r) {
                            self.err(
                                line,
                                format!(
                                    "العملية الحسابية تتطلب أرقاماً، وُجد '{}' و'{}'",
                                    l.display_name(),
                                    r.display_name()
                                ),
                            );
                        }
                        Ty::Num
                    }
                    BinaryOp::Eq
                    | BinaryOp::NotEq
                    | BinaryOp::Lt
                    | BinaryOp::LtEq
                    | BinaryOp::Gt
                    | BinaryOp::GtEq => Ty::Bool,
                    BinaryOp::And | BinaryOp::Or => Ty::Any,
                }
            }
            Expr::Call {
                callee,
                args,
                line: call_line,
            } => {
                let arg_tys: Vec<Ty> = args.iter().map(|a| self.infer_expr(a, *call_line)).collect();
                match callee.as_str() {
                    "print" | "اطبع" => Ty::Null,
                    "len" | "طول" => {
                        if arg_tys.len() != 1 {
                            self.err(*call_line, "len/طول تتوقع وسيطة واحدة");
                        } else if !matches!(arg_tys[0], Ty::Str | Ty::List | Ty::Map | Ty::Any) {
                            self.err(
                                *call_line,
                                format!("len/طول لا تدعم النوع '{}'", arg_tys[0].display_name()),
                            );
                        }
                        Ty::Num
                    }
                    "keys" | "مفاتيح" => {
                        if arg_tys.len() != 1 {
                            self.err(*call_line, "keys/مفاتيح تتوقع قاموساً واحداً");
                        } else if !matches!(arg_tys[0], Ty::Map | Ty::Any) {
                            self.err(
                                *call_line,
                                format!("keys/مفاتيح تتطلب قاموساً، وُجد '{}'", arg_tys[0].display_name()),
                            );
                        }
                        Ty::List
                    }
                    "push" | "أضف" | "اضف" => {
                        if arg_tys.len() != 2 {
                            self.err(*call_line, "push/أضف تتوقع وسيطتين (مصفوفة، قيمة)");
                        } else if !matches!(arg_tys[0], Ty::List | Ty::Any) {
                            self.err(
                                *call_line,
                                format!("push/أضف تتطلب مصفوفة كوسيطة أولى، وُجد '{}'", arg_tys[0].display_name()),
                            );
                        }
                        Ty::List
                    }
                    "str" | "نص" => {
                        if arg_tys.len() != 1 {
                            self.err(*call_line, "str/نص تتوقع وسيطة واحدة");
                        }
                        Ty::Str
                    }
                    "num" | "رقم" => {
                        if arg_tys.len() != 1 {
                            self.err(*call_line, "num/رقم تتوقع وسيطة واحدة");
                        }
                        Ty::Num
                    }
                    "type" | "نوع" => {
                        if arg_tys.len() != 1 {
                            self.err(*call_line, "type/نوع تتوقع وسيطة واحدة");
                        }
                        Ty::Str
                    }
                    "input" | "ادخل" | "أدخل" => {
                        if arg_tys.len() > 1 {
                            self.err(*call_line, "input/ادخل تتوقع 0 أو 1 وسيطة نصية");
                        }
                        Ty::Str
                    }
                    "read_file" | "اقرأ_ملف" | "اقرا_ملف" => {
                        if arg_tys.len() != 1 {
                            self.err(*call_line, "read_file/اقرأ_ملف تتوقع مسار ملف واحد");
                        } else if !Ty::Str.is_compatible_with(&arg_tys[0]) {
                            self.err(*call_line, format!("read_file/اقرأ_ملف تتطلب نصاً، وُجد '{}'", arg_tys[0].display_name()));
                        }
                        Ty::Str
                    }
                    "write_file" | "اكتب_ملف" => {
                        if arg_tys.len() != 2 {
                            self.err(*call_line, "write_file/اكتب_ملف تتوقع وسيطتين (مسار، محتوى)");
                        } else {
                            if !Ty::Str.is_compatible_with(&arg_tys[0]) {
                                self.err(*call_line, format!("مسار الملف يجب أن يكون نصاً، وُجد '{}'", arg_tys[0].display_name()));
                            }
                            if !Ty::Str.is_compatible_with(&arg_tys[1]) {
                                self.err(*call_line, format!("محتوى الملف يجب أن يكون نصاً، وُجد '{}'", arg_tys[1].display_name()));
                            }
                        }
                        Ty::Bool
                    }
                    "abs" | "مطلق" | "sqrt" | "جذر" | "floor" | "أرضية" | "ارضية" | "ceil" | "سقف" => {
                        if arg_tys.len() != 1 {
                            self.err(*call_line, format!("الدالة '{}' تتوقع وسيطة رقمية واحدة", callee));
                        } else if !Ty::Num.is_compatible_with(&arg_tys[0]) {
                            self.err(*call_line, format!("الدالة '{}' تتطلب رقماً، وُجد '{}'", callee, arg_tys[0].display_name()));
                        }
                        Ty::Num
                    }
                    "sin" | "جا" | "cos" | "جتا" | "tan" | "ظا" => {
                        if arg_tys.len() != 1 {
                            self.err(*call_line, format!("'{}' تتوقع زاوية رقمية واحدة", callee));
                        }
                        Ty::Num
                    }
                    "atan2" | "ظا_عكسي" | "pow" | "أس" | "اس" | "min" | "أدنى" | "ادنى" | "max" | "أقصى" | "اقصى" => {
                        if arg_tys.len() != 2 {
                            self.err(*call_line, format!("'{}' تتوقع وسيطتين رقميتين", callee));
                        }
                        Ty::Num
                    }
                    "clamp" | "حصر" | "lerp" | "مزج" => {
                        if arg_tys.len() != 3 {
                            self.err(*call_line, format!("'{}' تتوقع 3 وسائط رقمية", callee));
                        }
                        Ty::Num
                    }
                    "rand" | "عشوائي" | "time_ms" | "الوقت_مللي" => {
                        if !arg_tys.is_empty() {
                            self.err(*call_line, format!("'{}' لا تتوقع أي وسائط", callee));
                        }
                        Ty::Num
                    }
                    "vec3" | "متجه3" => {
                        if arg_tys.len() != 3 {
                            self.err(*call_line, "vec3/متجه3 تتوقع 3 إحداثيات (x, y, z)");
                        }
                        Ty::List
                    }
                    "dot3" | "ضرب_نقطي3" | "dist3" | "مسافة3" => {
                        if arg_tys.len() != 2 {
                            self.err(*call_line, format!("'{}' تتوقع متجهين (vec3)", callee));
                        }
                        Ty::Num
                    }
                    "cross3" | "ضرب_اتجاهي3" => {
                        if arg_tys.len() != 2 {
                            self.err(*call_line, "cross3/ضرب_اتجاهي3 تتوقع متجهين (vec3)");
                        }
                        Ty::List
                    }
                    "norm3" | "تطبيع3" => {
                        if arg_tys.len() != 1 {
                            self.err(*call_line, "norm3/تطبيع3 تتوقع متجهاً واحداً (vec3)");
                        }
                        Ty::List
                    }
                    "exit" | "خروج" => {
                        if arg_tys.len() > 1 {
                            self.err(*call_line, "exit/خروج تتوقع 0 أو 1 وسيطة رقمية");
                        } else if arg_tys.len() == 1 && !Ty::Num.is_compatible_with(&arg_tys[0]) {
                            self.err(*call_line, format!("رمز الخروج يجب أن يكون رقماً، وُجد '{}'", arg_tys[0].display_name()));
                        }
                        Ty::Null
                    }
                    other => {
                        if let Some(&expected_arity) = self.fn_arities.get(other) {
                            if arg_tys.len() != expected_arity {
                                self.err(
                                    *call_line,
                                    format!(
                                        "الدالة '{}' تتوقع {} وسائط، أُرسلت {}",
                                        other,
                                        expected_arity,
                                        arg_tys.len()
                                    ),
                                );
                            }
                        }
                        Ty::Any
                    }
                }
            }
        }
    }

    fn set_var(&mut self, name: String, ty: Ty, explicit_let: bool) {
        if !explicit_let {
            for scope in self.scopes.iter_mut().rev() {
                if scope.contains_key(&name) {
                    scope.insert(name, ty);
                    return;
                }
            }
        }
        if let Some(scope) = self.scopes.last_mut() {
            scope.insert(name, ty);
        }
    }

    fn lookup_var(&self, name: &str) -> Option<Ty> {
        for scope in self.scopes.iter().rev() {
            if let Some(ty) = scope.get(name) {
                return Some(ty.clone());
            }
        }
        None
    }
}
