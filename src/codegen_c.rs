use std::collections::{HashMap, HashSet};

use crate::ast::{BinaryOp, Expr, Stmt, UnaryOp};

/// Generates portable C99 code from a Renad AST.
/// Supports dynamic values, Unicode/Arabic identifiers, lists, maps, indexing, and for/while loops.
pub struct CCodegen {
    out: String,
    fn_decls: String,
    fn_defs: String,
    extern_decls: String,
    extern_wrappers: HashMap<String, String>,
    id_map: HashMap<String, String>,
    next_id: usize,
    next_tmp: usize,
    indent: usize,
    uses_sc: bool,
}

impl CCodegen {
    pub fn new() -> Self {
        Self {
            out: String::new(),
            fn_decls: String::new(),
            fn_defs: String::new(),
            extern_decls: String::new(),
            extern_wrappers: HashMap::new(),
            id_map: HashMap::new(),
            next_id: 0,
            next_tmp: 0,
            indent: 1,
            uses_sc: false,
        }
    }

    fn c_type_from_ann(ann: Option<&str>) -> &'static str {
        match ann.unwrap_or("num") {
            "int" | "عدد_صحيح" => "int",
            "float" | "عشري" => "float",
            "str" | "string" | "نص" => "const char *",
            "bool" | "منطقي" => "int",
            "void" | "فارغ" => "void",
            _ => "double",
        }
    }

    fn emit_extern_fn(
        &mut self,
        name: &str,
        params: &[(String, Option<String>)],
        ret_type: Option<&str>,
    ) {
        let mut c_param_types = Vec::new();
        let mut w_params = Vec::new();
        let mut call_args = Vec::new();
        for (i, (_pname, ptype)) in params.iter().enumerate() {
            let ct = Self::c_type_from_ann(ptype.as_deref());
            c_param_types.push(ct.to_string());
            let arg_name = format!("a{}", i);
            w_params.push(format!("RnVal {}", arg_name));
            let conv = match ct {
                "int" => {
                    if matches!(ptype.as_deref(), Some("bool") | Some("منطقي")) {
                        format!("rn_truthy({})", arg_name)
                    } else {
                        format!("(int)rn_to_num({}).num", arg_name)
                    }
                }
                "float" => format!("(float)rn_to_num({}).num", arg_name),
                "const char *" => format!("rn_to_str({}).str", arg_name),
                _ => format!("rn_to_num({}).num", arg_name),
            };
            call_args.push(conv);
        }
        let ret_ct = if ret_type.is_none() {
            "void"
        } else {
            Self::c_type_from_ann(ret_type)
        };
        let proto_params = if c_param_types.is_empty() {
            "void".to_string()
        } else {
            c_param_types.join(", ")
        };
        self.extern_decls.push_str(&format!("extern {} {}({});
", ret_ct, name, proto_params));

        let wrapper_name = format!("rn_ffi_{}", self.next_id);
        self.next_id += 1;
        let w_sig = format!(
            "static RnVal {}({})",
            wrapper_name,
            if w_params.is_empty() {
                "void".to_string()
            } else {
                w_params.join(", ")
            }
        );
        self.extern_decls.push_str(&format!("{};
", w_sig));
        let mut w_body = format!("{} {{
", w_sig);
        let c_call = format!("{}({})", name, call_args.join(", "));
        match ret_ct {
            "void" => {
                w_body.push_str(&format!("    {};
    return rn_null();
}}

", c_call));
            }
            "int" => {
                if matches!(ret_type, Some("bool") | Some("منطقي")) {
                    w_body.push_str(&format!("    return rn_bool({});
}}

", c_call));
                } else {
                    w_body.push_str(&format!("    return rn_num((double)({}));
}}

", c_call));
                }
            }
            "float" => {
                w_body.push_str(&format!("    return rn_num((double)({}));
}}

", c_call));
            }
            "const char *" => {
                w_body.push_str(&format!("    return rn_str_lit({});
}}

", c_call));
            }
            _ => {
                w_body.push_str(&format!("    return rn_num({});
}}

", c_call));
            }
        }
        self.fn_defs.push_str(&w_body);
        self.extern_wrappers.insert(name.to_string(), wrapper_name);
    }

    pub fn generate(&mut self, stmts: &[Stmt]) -> String {
        let mut user_fns = Vec::new();
        let mut top_level = Vec::new();
        let mut globals = HashSet::new();

        for stmt in stmts {
            match stmt {
                Stmt::FnDef { name, .. } => {
                    self.mangle(name);
                    user_fns.push(stmt);
                }
                Stmt::Assign { name, .. } => {
                    globals.insert(self.mangle(name));
                    top_level.push(stmt);
                }
                Stmt::For { var, .. } => {
                    globals.insert(self.mangle(var));
                    top_level.push(stmt);
                }
                Stmt::ExternFn { name, params, ret_type, .. } => {
                    self.emit_extern_fn(name, params, ret_type.as_deref());
                }
                Stmt::Import { .. } => {}
                _ => top_level.push(stmt),
            }
        }

        for stmt in &top_level {
            self.collect_top_globals(stmt, &mut globals);
        }

        for f in &user_fns {
            if let Stmt::FnDef {
                name,
                params,
                body,
                line: _,
            } = f
            {
                let c_name = self.mangle(name);
                let c_params: Vec<String> = params
                    .iter()
                    .map(|p| format!("RnVal {}", self.mangle(p)))
                    .collect();
                let sig = format!("static RnVal {}({})", c_name, c_params.join(", "));
                self.fn_decls.push_str(&format!("{};\n", sig));

                let mut fn_buf = String::new();
                fn_buf.push_str(&format!("{} {{\n", sig));

                let mut local_vars = HashSet::new();
                for p in params {
                    local_vars.insert(self.mangle(p));
                }
                self.collect_locals(body, &mut local_vars, &globals);
                let mut sorted_locals: Vec<&String> = local_vars.iter().collect();
                sorted_locals.sort();
                for lv in sorted_locals {
                    if !params.iter().any(|p| self.mangle(p) == *lv) {
                        fn_buf.push_str(&format!("    RnVal {} = rn_null();\n", lv));
                    }
                }

                let prev_indent = self.indent;
                self.indent = 1;
                for s in body {
                    self.emit_stmt_into(&mut fn_buf, s, true);
                }
                self.indent = prev_indent;
                fn_buf.push_str("    return rn_null();\n}\n\n");
                self.fn_defs.push_str(&fn_buf);
            }
        }

        let mut main_buf = String::new();
        self.indent = 1;
        for s in &top_level {
            self.emit_stmt_into(&mut main_buf, s, false);
        }

        self.out.push_str(C_RUNTIME);
        self.out.push('\n');

        if self.uses_sc {
            self.out.push_str("static RnVal _rn_sc;\n\n");
        }

        if !globals.is_empty() {
            let mut g_sorted: Vec<&String> = globals.iter().collect();
            g_sorted.sort();
            for g in g_sorted {
                self.out.push_str(&format!("static RnVal {};\n", g));
            }
            self.out.push('\n');
        }

        if !self.extern_decls.is_empty() {
            self.out.push_str("/* Extern C FFI prototypes */\n");
            self.out.push_str(&self.extern_decls);
            self.out.push('\n');
        }

        if !self.fn_decls.is_empty() {
            self.out.push_str("/* Forward declarations */\n");
            self.out.push_str(&self.fn_decls);
            self.out.push('\n');
            self.out.push_str(&self.fn_defs);
        }

        self.out.push_str("int main(void) {\n");
        self.out.push_str("    rn_arena_init();\n");
        if self.uses_sc {
            self.out.push_str("    _rn_sc = rn_null();\n");
        }
        let mut g_sorted: Vec<&String> = globals.iter().collect();
        g_sorted.sort();
        for g in g_sorted {
            self.out.push_str(&format!("    {} = rn_null();\n", g));
        }

        self.out.push_str(&main_buf);
        self.out.push_str("    rn_arena_free();\n");
        self.out.push_str("    return 0;\n}\n");

        self.out.clone()
    }

    fn collect_top_globals(&mut self, stmt: &Stmt, globals: &mut HashSet<String>) {
        match stmt {
            Stmt::Assign { name, .. } => {
                globals.insert(self.mangle(name));
            }
            Stmt::For { var, body, .. } => {
                globals.insert(self.mangle(var));
                for s in body {
                    self.collect_top_globals(s, globals);
                }
            }
            Stmt::If {
                branches,
                else_body,
                ..
            } => {
                for (_, body) in branches {
                    for s in body {
                        self.collect_top_globals(s, globals);
                    }
                }
                if let Some(body) = else_body {
                    for s in body {
                        self.collect_top_globals(s, globals);
                    }
                }
            }
            Stmt::While { body, .. } => {
                for s in body {
                    self.collect_top_globals(s, globals);
                }
            }
            _ => {}
        }
    }

    fn collect_locals(
        &mut self,
        stmts: &[Stmt],
        locals: &mut HashSet<String>,
        globals: &HashSet<String>,
    ) {
        for stmt in stmts {
            match stmt {
                Stmt::Assign {
                    name,
                    explicit_let,
                    ..
                } => {
                    let mangled = self.mangle(name);
                    if *explicit_let || !globals.contains(&mangled) {
                        locals.insert(mangled);
                    }
                }
                Stmt::For { var, body, .. } => {
                    let mangled = self.mangle(var);
                    if !globals.contains(&mangled) {
                        locals.insert(mangled);
                    }
                    self.collect_locals(body, locals, globals);
                }
                Stmt::If {
                    branches,
                    else_body,
                    ..
                } => {
                    for (_, body) in branches {
                        self.collect_locals(body, locals, globals);
                    }
                    if let Some(body) = else_body {
                        self.collect_locals(body, locals, globals);
                    }
                }
                Stmt::While { body, .. } => {
                    self.collect_locals(body, locals, globals);
                }
                _ => {}
            }
        }
    }

    fn emit_stmt_into(&mut self, buf: &mut String, stmt: &Stmt, in_fn: bool) {
        let pad = "    ".repeat(self.indent);
        match stmt {
            Stmt::Assign {
                name,
                type_ann,
                value,
                ..
            } => {
                let target = self.mangle(name);
                let val_c = self.emit_expr(value);
                if let Some(ann) = type_ann {
                    buf.push_str(&format!("{}/* type: {} */\n", pad, ann));
                }
                buf.push_str(&format!("{}{} = {};\n", pad, target, val_c));
            }
            Stmt::ExternFn { .. } => {}
            Stmt::IndexAssign {
                target,
                index,
                value,
                ..
            } => {
                let mut chain = Vec::new();
                let mut cur = target;
                while let Expr::Index { target: inner, index: iexpr, .. } = cur {
                    chain.push(iexpr);
                    cur = inner;
                }
                let root_c = match cur {
                    Expr::Ident(n) => format!("&{}", self.mangle(n)),
                    _ => "NULL".to_string(),
                };
                chain.reverse();
                let mut ptr_expr = root_c;
                for iexpr in chain {
                    let ic = self.emit_expr(iexpr);
                    ptr_expr = format!("rn_val_at_ptr({}, {})", ptr_expr, ic);
                }
                let idx_c = self.emit_expr(index);
                let val_c = self.emit_expr(value);
                buf.push_str(&format!("{}rn_set_index({}, {}, {});\n", pad, ptr_expr, idx_c, val_c));
            }
            Stmt::Import { .. } => {}
            Stmt::Expr { expr, .. } => {
                let expr_c = self.emit_expr(expr);
                buf.push_str(&format!("{}(void)({});\n", pad, expr_c));
            }
            Stmt::If {
                branches,
                else_body,
                ..
            } => {
                for (idx, (cond, body)) in branches.iter().enumerate() {
                    let cond_c = self.emit_expr(cond);
                    if idx == 0 {
                        buf.push_str(&format!("{}if (rn_truthy({})) {{\n", pad, cond_c));
                    } else {
                        buf.push_str(&format!("{}}} else if (rn_truthy({})) {{\n", pad, cond_c));
                    }
                    self.indent += 1;
                    for s in body {
                        self.emit_stmt_into(buf, s, in_fn);
                    }
                    self.indent -= 1;
                }
                if let Some(body) = else_body {
                    buf.push_str(&format!("{}}} else {{\n", pad));
                    self.indent += 1;
                    for s in body {
                        self.emit_stmt_into(buf, s, in_fn);
                    }
                    self.indent -= 1;
                }
                buf.push_str(&format!("{}}}\n", pad));
            }
            Stmt::While { cond, body, .. } => {
                let cond_c = self.emit_expr(cond);
                buf.push_str(&format!("{}while (rn_truthy({})) {{\n", pad, cond_c));
                self.indent += 1;
                for s in body {
                    self.emit_stmt_into(buf, s, in_fn);
                }
                self.indent -= 1;
                buf.push_str(&format!("{}}}\n", pad));
            }
            Stmt::For {
                var,
                iterable,
                body,
                ..
            } => {
                let v = self.mangle(var);
                let iter_c = self.emit_expr(iterable);
                let tmp_id = self.next_tmp;
                self.next_tmp += 1;
                let iter_var = format!("_rn_iter_{}", tmp_id);
                let idx_var = format!("_rn_idx_{}", tmp_id);
                buf.push_str(&format!("{}{{\n", pad));
                buf.push_str(&format!("{}    RnVal {} = rn_iter_source({});\n", pad, iter_var, iter_c));
                buf.push_str(&format!(
                    "{}    size_t _rn_len_{} = (size_t)rn_len({}).num;\n",
                    pad, tmp_id, iter_var
                ));
                buf.push_str(&format!(
                    "{}    for (size_t {} = 0; {} < _rn_len_{}; {}++) {{\n",
                    pad, idx_var, idx_var, tmp_id, idx_var
                ));
                buf.push_str(&format!(
                    "{}        {} = rn_index({}, rn_num((double){}));\n",
                    pad, v, iter_var, idx_var
                ));
                self.indent += 2;
                for s in body {
                    self.emit_stmt_into(buf, s, in_fn);
                }
                self.indent -= 2;
                buf.push_str(&format!("{}    }}\n", pad));
                buf.push_str(&format!("{}}}\n", pad));
            }
            Stmt::Break { .. } => {
                buf.push_str(&format!("{}break;\n", pad));
            }
            Stmt::Continue { .. } => {
                buf.push_str(&format!("{}continue;\n", pad));
            }
            Stmt::Return { value, .. } => {
                if in_fn {
                    let val_c = match value {
                        Some(expr) => self.emit_expr(expr),
                        None => "rn_null()".to_string(),
                    };
                    buf.push_str(&format!("{}return {};\n", pad, val_c));
                } else {
                    buf.push_str(&format!("{}rn_arena_free();\n", pad));
                    buf.push_str(&format!("{}return 0;\n", pad));
                }
            }
            Stmt::FnDef { .. } => {}
        }
    }

    fn emit_expr(&mut self, expr: &Expr) -> String {
        match expr {
            Expr::Number(n) => format!("rn_num({:?})", n),
            Expr::StringLit(s) => format!("rn_str_lit(\"{}\")", escape_c_string(s)),
            Expr::Bool(b) => format!("rn_bool({})", if *b { 1 } else { 0 }),
            Expr::Null => "rn_null()".to_string(),
            Expr::Ident(name) => self.mangle(name),
            Expr::List(elems) => {
                if elems.is_empty() {
                    return "rn_list_new(0)".to_string();
                }
                let items: Vec<String> = elems.iter().map(|e| self.emit_expr(e)).collect();
                format!("rn_list_of({}, (RnVal[]){{ {} }})", items.len(), items.join(", "))
            }
            Expr::Map(pairs) => {
                if pairs.is_empty() {
                    return "rn_map_new(0)".to_string();
                }
                let mut flat = Vec::with_capacity(pairs.len() * 2);
                for (k, v) in pairs {
                    flat.push(self.emit_expr(k));
                    flat.push(self.emit_expr(v));
                }
                format!("rn_map_of({}, (RnVal[]){{ {} }})", pairs.len(), flat.join(", "))
            }
            Expr::Index { target, index, .. } => {
                let t = self.emit_expr(target);
                let i = self.emit_expr(index);
                format!("rn_index({}, {})", t, i)
            }
            Expr::Unary { op, right } => {
                let r = self.emit_expr(right);
                match op {
                    UnaryOp::Neg => format!("rn_neg({})", r),
                    UnaryOp::Not => format!("rn_bool(!rn_truthy({}))", r),
                }
            }
            Expr::Binary { left, op, right } => {
                let l = self.emit_expr(left);
                let r = self.emit_expr(right);
                match op {
                    BinaryOp::Add => format!("rn_add({}, {})", l, r),
                    BinaryOp::Sub => format!("rn_sub({}, {})", l, r),
                    BinaryOp::Mul => format!("rn_mul({}, {})", l, r),
                    BinaryOp::Div => format!("rn_div({}, {})", l, r),
                    BinaryOp::Mod => format!("rn_mod({}, {})", l, r),
                    BinaryOp::Eq => format!("rn_eq({}, {})", l, r),
                    BinaryOp::NotEq => format!("rn_neq({}, {})", l, r),
                    BinaryOp::Lt => format!("rn_lt({}, {})", l, r),
                    BinaryOp::LtEq => format!("rn_lte({}, {})", l, r),
                    BinaryOp::Gt => format!("rn_gt({}, {})", l, r),
                    BinaryOp::GtEq => format!("rn_gte({}, {})", l, r),
                    BinaryOp::And => {
                        self.uses_sc = true;
                        format!("((_rn_sc = ({})), rn_truthy(_rn_sc) ? ({}) : _rn_sc)", l, r)
                    }
                    BinaryOp::Or => {
                        self.uses_sc = true;
                        format!("((_rn_sc = ({})), rn_truthy(_rn_sc) ? _rn_sc : ({}))", l, r)
                    }
                }
            }
            Expr::Call { callee, args, .. } => {
                let arg_exprs: Vec<String> = args.iter().map(|a| self.emit_expr(a)).collect();
                match callee.as_str() {
                    "print" | "اطبع" => {
                        let mut parts = Vec::new();
                        for (i, a) in arg_exprs.iter().enumerate() {
                            if i > 0 {
                                parts.push("putchar(' ')".to_string());
                            }
                            parts.push(format!("rn_print_val({})", a));
                        }
                        parts.push("putchar('\\n')".to_string());
                        parts.push("rn_null()".to_string());
                        format!("({})", parts.join(", "))
                    }
                    "len" | "طول" => {
                        if let Some(a) = arg_exprs.first() {
                            format!("rn_len({})", a)
                        } else {
                            "rn_num(0.0)".to_string()
                        }
                    }
                    "keys" | "مفاتيح" => {
                        if let Some(a) = arg_exprs.first() {
                            format!("rn_map_keys({})", a)
                        } else {
                            "rn_list_new(0)".to_string()
                        }
                    }
                    "push" | "أضف" | "اضف" => {
                        if arg_exprs.len() == 2 {
                            format!("rn_list_push({}, {})", arg_exprs[0], arg_exprs[1])
                        } else {
                            "rn_null()".to_string()
                        }
                    }
                    "str" | "نص" => {
                        if let Some(a) = arg_exprs.first() {
                            format!("rn_to_str({})", a)
                        } else {
                            "rn_str_lit(\"\")".to_string()
                        }
                    }
                    "num" | "رقم" => {
                        if let Some(a) = arg_exprs.first() {
                            format!("rn_to_num({})", a)
                        } else {
                            "rn_num(0.0)".to_string()
                        }
                    }
                    "type" | "نوع" => {
                        if let Some(a) = arg_exprs.first() {
                            format!("rn_type_of({})", a)
                        } else {
                            "rn_str_lit(\"null\")".to_string()
                        }
                    }
                    "input" | "ادخل" | "أدخل" => {
                        if let Some(a) = arg_exprs.first() {
                            format!("rn_input({})", a)
                        } else {
                            "rn_input(rn_null())".to_string()
                        }
                    }
                    "read_file" | "اقرأ_ملف" | "اقرا_ملف" => {
                        if let Some(a) = arg_exprs.first() {
                            format!("rn_read_file({})", a)
                        } else {
                            "rn_str_lit(\"\")".to_string()
                        }
                    }
                    "write_file" | "اكتب_ملف" => {
                        if arg_exprs.len() == 2 {
                            format!("rn_write_file({}, {})", arg_exprs[0], arg_exprs[1])
                        } else {
                            "rn_bool(0)".to_string()
                        }
                    }
                    "abs" | "مطلق" => {
                        if let Some(a) = arg_exprs.first() {
                            format!("rn_abs({})", a)
                        } else {
                            "rn_num(0.0)".to_string()
                        }
                    }
                    "sqrt" | "جذر" => {
                        if let Some(a) = arg_exprs.first() {
                            format!("rn_sqrt({})", a)
                        } else {
                            "rn_num(0.0)".to_string()
                        }
                    }
                    "floor" | "أرضية" | "ارضية" => {
                        if let Some(a) = arg_exprs.first() {
                            format!("rn_floor({})", a)
                        } else {
                            "rn_num(0.0)".to_string()
                        }
                    }
                    "ceil" | "سقف" => {
                        if let Some(a) = arg_exprs.first() {
                            format!("rn_ceil({})", a)
                        } else {
                            "rn_num(0.0)".to_string()
                        }
                    }
                    "sin" | "جا" => format!("rn_sin({})", arg_exprs.first().cloned().unwrap_or_else(|| "rn_num(0.0)".to_string())),
                    "cos" | "جتا" => format!("rn_cos({})", arg_exprs.first().cloned().unwrap_or_else(|| "rn_num(0.0)".to_string())),
                    "tan" | "ظا" => format!("rn_tan({})", arg_exprs.first().cloned().unwrap_or_else(|| "rn_num(0.0)".to_string())),
                    "atan2" | "ظا_عكسي" => if arg_exprs.len() == 2 { format!("rn_atan2({}, {})", arg_exprs[0], arg_exprs[1]) } else { "rn_num(0.0)".to_string() },
                    "pow" | "أس" | "اس" => if arg_exprs.len() == 2 { format!("rn_pow({}, {})", arg_exprs[0], arg_exprs[1]) } else { "rn_num(0.0)".to_string() },
                    "min" | "أدنى" | "ادنى" => if arg_exprs.len() == 2 { format!("rn_min({}, {})", arg_exprs[0], arg_exprs[1]) } else { "rn_num(0.0)".to_string() },
                    "max" | "أقصى" | "اقصى" => if arg_exprs.len() == 2 { format!("rn_max({}, {})", arg_exprs[0], arg_exprs[1]) } else { "rn_num(0.0)".to_string() },
                    "clamp" | "حصر" => if arg_exprs.len() == 3 { format!("rn_clamp({}, {}, {})", arg_exprs[0], arg_exprs[1], arg_exprs[2]) } else { "rn_num(0.0)".to_string() },
                    "lerp" | "مزج" => if arg_exprs.len() == 3 { format!("rn_lerp({}, {}, {})", arg_exprs[0], arg_exprs[1], arg_exprs[2]) } else { "rn_num(0.0)".to_string() },
                    "rand" | "عشوائي" => "rn_rand()".to_string(),
                    "time_ms" | "الوقت_مللي" => "rn_time_ms()".to_string(),
                    "vec3" | "متجه3" => if arg_exprs.len() == 3 { format!("rn_vec3({}, {}, {})", arg_exprs[0], arg_exprs[1], arg_exprs[2]) } else { "rn_list_new(0)".to_string() },
                    "dot3" | "ضرب_نقطي3" => if arg_exprs.len() == 2 { format!("rn_dot3({}, {})", arg_exprs[0], arg_exprs[1]) } else { "rn_num(0.0)".to_string() },
                    "cross3" | "ضرب_اتجاهي3" => if arg_exprs.len() == 2 { format!("rn_cross3({}, {})", arg_exprs[0], arg_exprs[1]) } else { "rn_list_new(0)".to_string() },
                    "norm3" | "تطبيع3" => format!("rn_norm3({})", arg_exprs.first().cloned().unwrap_or_else(|| "rn_list_new(0)".to_string())),
                    "dist3" | "مسافة3" => if arg_exprs.len() == 2 { format!("rn_dist3({}, {})", arg_exprs[0], arg_exprs[1]) } else { "rn_num(0.0)".to_string() },
                    "exit" | "خروج" => {
                        if let Some(a) = arg_exprs.first() {
                            format!("rn_exit({})", a)
                        } else {
                            "rn_exit(rn_num(0.0))".to_string()
                        }
                    }
                    _ => {
                        if let Some(w_fn) = self.extern_wrappers.get(callee) {
                            format!("{}({})", w_fn, arg_exprs.join(", "))
                        } else {
                            let c_fn = self.mangle(callee);
                            format!("{}({})", c_fn, arg_exprs.join(", "))
                        }
                    }
                }
            }
        }
    }

    fn mangle(&mut self, name: &str) -> String {
        if let Some(existing) = self.id_map.get(name) {
            return existing.clone();
        }
        let mangled = if is_safe_c_ident(name) {
            format!("rn_id_{}", name)
        } else {
            let id = self.next_id;
            self.next_id += 1;
            format!("rn_u_{}", id)
        };
        self.id_map.insert(name.to_string(), mangled.clone());
        mangled
    }
}

fn is_safe_c_ident(s: &str) -> bool {
    let mut chars = s.chars();
    match chars.next() {
        Some(c) if c.is_ascii_alphabetic() || c == '_' => {}
        _ => return false,
    }
    chars.all(|c| c.is_ascii_alphanumeric() || c == '_')
}

fn escape_c_string(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    for c in s.chars() {
        match c {
            '\\' => out.push_str("\\\\"),
            '"' => out.push_str("\\\""),
            '\n' => out.push_str("\\n"),
            '\r' => out.push_str("\\r"),
            '\t' => out.push_str("\\t"),
            other => out.push(other),
        }
    }
    out
}

const C_RUNTIME: &str = r#"/* Generated by Renad (ريناد) v0.6.2 C Code Generator */
#include <stdio.h>
#include <stdlib.h>
#include <string.h>
#include <math.h>
#include <time.h>

typedef struct RnArenaNode {
    void *ptr;
    struct RnArenaNode *next;
} RnArenaNode;

static RnArenaNode *rn_arena_head = NULL;

static void rn_arena_init(void) {
    rn_arena_head = NULL;
}

static void rn_arena_free(void) {
    RnArenaNode *cur = rn_arena_head;
    while (cur) {
        RnArenaNode *next = cur->next;
        free(cur->ptr);
        free(cur);
        cur = next;
    }
    rn_arena_head = NULL;
}

static void rn_fatal(const char *msg) {
    fprintf(stderr, "Renad runtime error: %s\n", msg);
    rn_arena_free();
    exit(1);
}

static void *rn_arena_alloc(size_t size) {
    void *p = malloc(size > 0 ? size : 1);
    if (!p) {
        fprintf(stderr, "Renad: out of memory\n");
        rn_arena_free();
        exit(1);
    }
    RnArenaNode *node = (RnArenaNode *)malloc(sizeof(RnArenaNode));
    if (!node) {
        free(p);
        fprintf(stderr, "Renad: out of memory\n");
        rn_arena_free();
        exit(1);
    }
    node->ptr = p;
    node->next = rn_arena_head;
    rn_arena_head = node;
    return p;
}

static void *rn_arena_track(void *p) {
    if (!p) {
        fprintf(stderr, "Renad: out of memory\n");
        rn_arena_free();
        exit(1);
    }
    RnArenaNode *node = (RnArenaNode *)malloc(sizeof(RnArenaNode));
    if (!node) {
        free(p);
        fprintf(stderr, "Renad: out of memory\n");
        rn_arena_free();
        exit(1);
    }
    node->ptr = p;
    node->next = rn_arena_head;
    rn_arena_head = node;
    return p;
}

typedef enum {
    RN_NULL,
    RN_NUM,
    RN_BOOL,
    RN_STR,
    RN_LIST,
    RN_MAP
} RnKind;

typedef struct RnVal RnVal;

typedef struct {
    RnVal *items;
    size_t len;
    size_t cap;
} RnList;

typedef struct {
    char *key;
    RnVal *val;
} RnMapEntry;

typedef struct {
    RnMapEntry *entries;
    size_t len;
    size_t cap;
} RnMap;

struct RnVal {
    RnKind kind;
    double num;
    int boolean;
    const char *str;
    RnList *list;
    RnMap *map;
};

static char *rn_format_owned(RnVal v);
static int rn_values_eq(RnVal a, RnVal b);

static RnVal rn_null(void) {
    RnVal v = { RN_NULL, 0.0, 0, NULL, NULL, NULL };
    return v;
}

static RnVal rn_num(double n) {
    RnVal v = { RN_NUM, n, 0, NULL, NULL, NULL };
    return v;
}

static RnVal rn_bool(int b) {
    RnVal v = { RN_BOOL, 0.0, b ? 1 : 0, NULL, NULL, NULL };
    return v;
}

static RnVal rn_str_lit(const char *s) {
    RnVal v = { RN_STR, 0.0, 0, s, NULL, NULL };
    return v;
}

static void rn_check_realloc(void *ptr) {
    if (!ptr) {
        fprintf(stderr, "Renad: out of memory\n");
        rn_arena_free();
        exit(1);
    }
}

static RnVal rn_list_new(size_t initial_cap) {
    RnList *lst = (RnList *)rn_arena_alloc(sizeof(RnList));
    lst->cap = initial_cap > 0 ? initial_cap : 4;
    lst->len = 0;
    lst->items = (RnVal *)rn_arena_alloc(sizeof(RnVal) * lst->cap);
    RnVal v = { RN_LIST, 0.0, 0, NULL, lst, NULL };
    return v;
}

static void rn_list_push_mut(RnVal *list_val, RnVal item) {
    RnList *lst = list_val->list;
    if (lst->len >= lst->cap) {
        size_t new_cap = lst->cap * 2;
        RnVal *new_items = (RnVal *)rn_arena_alloc(sizeof(RnVal) * new_cap);
        memcpy(new_items, lst->items, sizeof(RnVal) * lst->len);
        lst->items = new_items;
        lst->cap = new_cap;
    }
    lst->items[lst->len++] = item;
}

static RnVal rn_list_of(size_t count, const RnVal *items) {
    RnVal lst = rn_list_new(count);
    for (size_t i = 0; i < count; i++) {
        rn_list_push_mut(&lst, items[i]);
    }
    return lst;
}

static RnVal rn_list_push(RnVal list_val, RnVal item) {
    if (list_val.kind != RN_LIST || !list_val.list) {
        rn_fatal("push requires a list");
    }
    RnVal out = rn_list_new(list_val.list->len + 1);
    for (size_t i = 0; i < list_val.list->len; i++) {
        rn_list_push_mut(&out, list_val.list->items[i]);
    }
    rn_list_push_mut(&out, item);
    return out;
}

static RnVal rn_map_new(size_t initial_cap) {
    RnMap *m = (RnMap *)rn_arena_alloc(sizeof(RnMap));
    m->cap = initial_cap > 0 ? initial_cap : 4;
    m->len = 0;
    m->entries = (RnMapEntry *)rn_arena_alloc(sizeof(RnMapEntry) * m->cap);
    RnVal v = { RN_MAP, 0.0, 0, NULL, NULL, m };
    return v;
}

static void rn_map_set_mut(RnVal *map_val, RnVal key_val, RnVal item) {
    RnMap *m = map_val->map;
    char *k_tmp = rn_format_owned(key_val);
    for (size_t i = 0; i < m->len; i++) {
        if (strcmp(m->entries[i].key, k_tmp) == 0) {
            *(m->entries[i].val) = item;
            free(k_tmp);
            return;
        }
    }
    if (m->len >= m->cap) {
        size_t new_cap = m->cap * 2;
        RnMapEntry *new_entries = (RnMapEntry *)rn_arena_alloc(sizeof(RnMapEntry) * new_cap);
        memcpy(new_entries, m->entries, sizeof(RnMapEntry) * m->len);
        m->entries = new_entries;
        m->cap = new_cap;
    }
    m->entries[m->len].key = (char *)rn_arena_track(k_tmp);
    m->entries[m->len].val = (RnVal *)rn_arena_alloc(sizeof(RnVal));
    *(m->entries[m->len].val) = item;
    m->len++;
}

static RnVal rn_map_of(size_t pair_count, const RnVal *kv) {
    RnVal m = rn_map_new(pair_count);
    for (size_t i = 0; i < pair_count; i++) {
        rn_map_set_mut(&m, kv[i * 2], kv[i * 2 + 1]);
    }
    return m;
}

static RnVal rn_map_keys(RnVal map_val) {
    if (map_val.kind != RN_MAP || !map_val.map) {
        rn_fatal("keys requires a map");
    }
    RnVal out = rn_list_new(map_val.map->len);
    for (size_t i = 0; i < map_val.map->len; i++) {
        rn_list_push_mut(&out, rn_str_lit(map_val.map->entries[i].key));
    }
    return out;
}

static RnVal rn_iter_source(RnVal v) {
    if (v.kind == RN_MAP) return rn_map_keys(v);
    return v;
}

static long long rn_require_index(RnVal index_val) {
    if (index_val.kind != RN_NUM || !isfinite(index_val.num)) {
        rn_fatal("index must be a finite number");
    }
    long long idx = (long long)index_val.num;
    if (idx < 0) {
        rn_fatal("negative index");
    }
    return idx;
}

static RnVal *rn_val_at_ptr(RnVal *target, RnVal index_val) {
    if (!target) rn_fatal("null target for nested index assignment");
    if (target->kind == RN_LIST && target->list) {
        long long idx = rn_require_index(index_val);
        if ((size_t)idx >= target->list->len) {
            rn_fatal("nested list index out of bounds");
        }
        return &target->list->items[idx];
    }
    if (target->kind == RN_MAP && target->map) {
        char *k = rn_format_owned(index_val);
        for (size_t i = 0; i < target->map->len; i++) {
            if (strcmp(target->map->entries[i].key, k) == 0) {
                free(k);
                return target->map->entries[i].val;
            }
        }
        free(k);
        rn_fatal("nested map key not found");
    }
    rn_fatal("nested index target is not a list or map");
    return NULL;
}

static void rn_set_index(RnVal *target, RnVal index_val, RnVal item) {
    if (target->kind == RN_LIST && target->list) {
        long long idx = rn_require_index(index_val);
        if ((size_t)idx >= target->list->len) {
            rn_fatal("list index out of bounds");
        }
        target->list->items[idx] = item;
        return;
    }
    if (target->kind == RN_MAP && target->map) {
        rn_map_set_mut(target, index_val, item);
        return;
    }
    rn_fatal("target is not a list or map");
}

static int rn_truthy(RnVal v) {
    switch (v.kind) {
        case RN_NULL: return 0;
        case RN_BOOL: return v.boolean;
        case RN_NUM:  return v.num != 0.0;
        case RN_STR:  return v.str != NULL && v.str[0] != '\0';
        case RN_LIST: return v.list != NULL && v.list->len > 0;
        case RN_MAP:  return v.map != NULL && v.map->len > 0;
    }
    return 0;
}

static char *rn_format_owned(RnVal v) {
    char *buf = (char *)malloc(128);
    rn_check_realloc(buf);
    switch (v.kind) {
        case RN_NULL: strcpy(buf, "null"); return buf;
        case RN_BOOL: strcpy(buf, v.boolean ? "true" : "false"); return buf;
        case RN_NUM:
            if (isfinite(v.num) && floor(v.num) == v.num) {
                snprintf(buf, 128, "%lld", (long long)v.num);
            } else {
                snprintf(buf, 128, "%.15g", v.num);
            }
            return buf;
        case RN_STR: {
            size_t len = strlen(v.str ? v.str : "");
            free(buf);
            buf = (char *)malloc(len + 1);
            rn_check_realloc(buf);
            strcpy(buf, v.str ? v.str : "");
            return buf;
        }
        case RN_LIST: {
            free(buf);
            size_t cap = 64, used = 0;
            buf = (char *)malloc(cap);
            rn_check_realloc(buf);
            buf[used++] = '[';
            if (v.list) {
                for (size_t i = 0; i < v.list->len; i++) {
                    if (i > 0) {
                        if (used + 3 >= cap) {
                            cap *= 2;
                            buf = (char *)realloc(buf, cap);
                            rn_check_realloc(buf);
                        }
                        buf[used++] = ',';
                        buf[used++] = ' ';
                    }
                    char *part = rn_format_owned(v.list->items[i]);
                    size_t plen = strlen(part);
                    while (used + plen + 2 >= cap) {
                        cap *= 2;
                        buf = (char *)realloc(buf, cap);
                        rn_check_realloc(buf);
                    }
                    memcpy(buf + used, part, plen);
                    used += plen;
                    free(part);
                }
            }
            buf[used++] = ']';
            buf[used] = '\0';
            return buf;
        }
        case RN_MAP: {
            free(buf);
            size_t cap = 64, used = 0;
            buf = (char *)malloc(cap);
            rn_check_realloc(buf);
            buf[used++] = '{';
            if (v.map) {
                for (size_t i = 0; i < v.map->len; i++) {
                    if (i > 0) {
                        if (used + 3 >= cap) {
                            cap *= 2;
                            buf = (char *)realloc(buf, cap);
                            rn_check_realloc(buf);
                        }
                        buf[used++] = ',';
                        buf[used++] = ' ';
                    }
                    size_t klen = strlen(v.map->entries[i].key);
                    char *vpart = rn_format_owned(*(v.map->entries[i].val));
                    size_t vlen = strlen(vpart);
                    while (used + klen + vlen + 6 >= cap) {
                        cap *= 2;
                        buf = (char *)realloc(buf, cap);
                        rn_check_realloc(buf);
                    }
                    buf[used++] = '"';
                    memcpy(buf + used, v.map->entries[i].key, klen);
                    used += klen;
                    buf[used++] = '"';
                    buf[used++] = ':';
                    buf[used++] = ' ';
                    memcpy(buf + used, vpart, vlen);
                    used += vlen;
                    free(vpart);
                }
            }
            buf[used++] = '}';
            buf[used] = '\0';
            return buf;
        }
    }
    strcpy(buf, "null");
    return buf;
}

static void rn_print_val(RnVal v) {
    char *s = rn_format_owned(v);
    fputs(s, stdout);
    free(s);
}

static RnVal rn_to_str(RnVal v) {
    if (v.kind == RN_STR) return v;
    char *owned = rn_format_owned(v);
    return rn_str_lit((const char *)rn_arena_track(owned));
}

static RnVal rn_to_num(RnVal v) {
    if (v.kind == RN_NUM) return v;
    if (v.kind == RN_BOOL) return rn_num(v.boolean ? 1.0 : 0.0);
    if (v.kind == RN_STR && v.str) {
        char *end = NULL;
        double val = strtod(v.str, &end);
        if (end == v.str || *end != '\0') {
            rn_fatal("cannot convert string to number");
        }
        return rn_num(val);
    }
    rn_fatal("cannot convert value to number");
    return rn_num(0.0);
}

static RnVal rn_len(RnVal v) {
    if (v.kind == RN_LIST && v.list) return rn_num((double)v.list->len);
    if (v.kind == RN_MAP && v.map) return rn_num((double)v.map->len);
    if (v.kind != RN_STR || !v.str) return rn_num(0.0);
    size_t count = 0;
    const unsigned char *p = (const unsigned char *)v.str;
    while (*p) {
        if ((*p & 0xC0) != 0x80) count++;
        p++;
    }
    return rn_num((double)count);
}

static RnVal rn_index(RnVal target, RnVal index_val) {
    if (target.kind == RN_MAP && target.map) {
        char *k = rn_format_owned(index_val);
        for (size_t i = 0; i < target.map->len; i++) {
            if (strcmp(target.map->entries[i].key, k) == 0) {
                free(k);
                return *(target.map->entries[i].val);
            }
        }
        fprintf(stderr, "Renad runtime error: key '%s' not found in map\n", k);
        free(k);
        rn_arena_free();
        exit(1);
    }
    long long idx = rn_require_index(index_val);
    if (target.kind == RN_LIST && target.list) {
        if ((size_t)idx >= target.list->len) {
            rn_fatal("list index out of bounds");
        }
        return target.list->items[idx];
    }
    if (target.kind == RN_STR && target.str) {
        const unsigned char *p = (const unsigned char *)target.str;
        long long cur = 0;
        while (*p) {
            if (cur == idx) {
                size_t bytes = 1;
                if ((*p & 0xE0) == 0xC0) bytes = 2;
                else if ((*p & 0xF0) == 0xE0) bytes = 3;
                else if ((*p & 0xF8) == 0xF0) bytes = 4;
                char *ch = (char *)rn_arena_alloc(bytes + 1);
                memcpy(ch, p, bytes);
                ch[bytes] = '\0';
                return rn_str_lit(ch);
            }
            p++;
            while (*p && ((*p & 0xC0) == 0x80)) p++;
            cur++;
        }
        rn_fatal("string index out of bounds");
    }
    rn_fatal("cannot index this value");
    return rn_null();
}

static RnVal rn_type_of(RnVal v) {
    switch (v.kind) {
        case RN_NULL: return rn_str_lit("null");
        case RN_NUM:  return rn_str_lit("number");
        case RN_BOOL: return rn_str_lit("bool");
        case RN_STR:  return rn_str_lit("string");
        case RN_LIST: return rn_str_lit("list");
        case RN_MAP:  return rn_str_lit("map");
    }
    return rn_str_lit("null");
}

static RnVal rn_input(RnVal prompt) {
    if (prompt.kind != RN_NULL) {
        rn_print_val(prompt);
        fflush(stdout);
    }
    size_t cap = 128, len = 0;
    char *buf = (char *)malloc(cap);
    rn_check_realloc(buf);
    int ch;
    while ((ch = fgetc(stdin)) != EOF && ch != '\n') {
        if (len + 2 >= cap) {
            cap *= 2;
            buf = (char *)realloc(buf, cap);
            rn_check_realloc(buf);
        }
        buf[len++] = (char)ch;
    }
    if (len > 0 && buf[len - 1] == '\r') len--;
    buf[len] = '\0';
    return rn_str_lit((const char *)rn_arena_track(buf));
}

static RnVal rn_read_file(RnVal path_val) {
    char *path = rn_format_owned(path_val);
    FILE *fp = fopen(path, "rb");
    if (!fp) {
        fprintf(stderr, "Renad runtime error: could not read file '%s'\n", path);
        free(path);
        rn_arena_free();
        exit(1);
    }
    fseek(fp, 0, SEEK_END);
    long sz = ftell(fp);
    if (sz < 0) {
        fclose(fp);
        free(path);
        rn_fatal("could not determine file size");
    }
    fseek(fp, 0, SEEK_SET);
    char *data = (char *)rn_arena_alloc((size_t)sz + 1);
    size_t nread = fread(data, 1, (size_t)sz, fp);
    fclose(fp);
    data[nread] = '\0';
    free(path);
    return rn_str_lit(data);
}

static RnVal rn_write_file(RnVal path_val, RnVal content_val) {
    char *path = rn_format_owned(path_val);
    char *content = rn_format_owned(content_val);
    FILE *fp = fopen(path, "wb");
    if (!fp) {
        free(path);
        free(content);
        return rn_bool(0);
    }
    size_t len = strlen(content);
    size_t written = fwrite(content, 1, len, fp);
    fclose(fp);
    free(path);
    free(content);
    return rn_bool(written == len);
}

static RnVal rn_abs(RnVal v) {
    return rn_num(fabs(v.num));
}

static RnVal rn_sqrt(RnVal v) {
    if (v.num < 0.0) {
        rn_fatal("sqrt requires a non-negative number");
    }
    return rn_num(sqrt(v.num));
}

static RnVal rn_floor(RnVal v) {
    return rn_num(floor(v.num));
}

static RnVal rn_ceil(RnVal v) {
    return rn_num(ceil(v.num));
}

static double rn_require_num(RnVal v, const char *fn_name) {
    if (v.kind != RN_NUM) {
        rn_fatal(fn_name);
    }
    return v.num;
}

static void rn_require_vec3(RnVal v, double out[3], const char *fn_name) {
    if (v.kind != RN_LIST || !v.list || v.list->len != 3) {
        rn_fatal(fn_name);
    }
    for (int i = 0; i < 3; i++) {
        if (v.list->items[i].kind != RN_NUM) {
            rn_fatal(fn_name);
        }
        out[i] = v.list->items[i].num;
    }
}

static RnVal rn_sin(RnVal v) { return rn_num(sin(rn_require_num(v, "sin requires number"))); }
static RnVal rn_cos(RnVal v) { return rn_num(cos(rn_require_num(v, "cos requires number"))); }
static RnVal rn_tan(RnVal v) { return rn_num(tan(rn_require_num(v, "tan requires number"))); }
static RnVal rn_atan2(RnVal y, RnVal x) { return rn_num(atan2(rn_require_num(y, "atan2 requires numbers"), rn_require_num(x, "atan2 requires numbers"))); }
static RnVal rn_pow(RnVal a, RnVal b) { return rn_num(pow(rn_require_num(a, "pow requires numbers"), rn_require_num(b, "pow requires numbers"))); }
static RnVal rn_min(RnVal a, RnVal b) {
    double x = rn_require_num(a, "min requires numbers");
    double y = rn_require_num(b, "min requires numbers");
    return rn_num(x < y ? x : y);
}
static RnVal rn_max(RnVal a, RnVal b) {
    double x = rn_require_num(a, "max requires numbers");
    double y = rn_require_num(b, "max requires numbers");
    return rn_num(x > y ? x : y);
}
static RnVal rn_clamp(RnVal v, RnVal lo, RnVal hi) {
    double x = rn_require_num(v, "clamp requires numbers");
    double l = rn_require_num(lo, "clamp requires numbers");
    double h = rn_require_num(hi, "clamp requires numbers");
    if (x < l) x = l;
    if (x > h) x = h;
    return rn_num(x);
}
static RnVal rn_lerp(RnVal a, RnVal b, RnVal t) {
    double x = rn_require_num(a, "lerp requires numbers");
    double y = rn_require_num(b, "lerp requires numbers");
    double k = rn_require_num(t, "lerp requires numbers");
    return rn_num(x + (y - x) * k);
}
static RnVal rn_rand(void) {
    static int seeded = 0;
    if (!seeded) {
        srand((unsigned int)time(NULL));
        seeded = 1;
    }
    return rn_num((double)rand() / ((double)RAND_MAX + 1.0));
}
static RnVal rn_time_ms(void) {
    return rn_num((double)clock() * 1000.0 / (double)CLOCKS_PER_SEC);
}
static RnVal rn_vec3(RnVal x, RnVal y, RnVal z) {
    RnVal items[3];
    items[0] = rn_num(rn_require_num(x, "vec3 requires 3 numbers"));
    items[1] = rn_num(rn_require_num(y, "vec3 requires 3 numbers"));
    items[2] = rn_num(rn_require_num(z, "vec3 requires 3 numbers"));
    return rn_list_of(3, items);
}
static RnVal rn_dot3(RnVal a, RnVal b) {
    double va[3], vb[3];
    rn_require_vec3(a, va, "dot3 requires vec3");
    rn_require_vec3(b, vb, "dot3 requires vec3");
    return rn_num(va[0] * vb[0] + va[1] * vb[1] + va[2] * vb[2]);
}
static RnVal rn_cross3(RnVal a, RnVal b) {
    double va[3], vb[3];
    RnVal items[3];
    rn_require_vec3(a, va, "cross3 requires vec3");
    rn_require_vec3(b, vb, "cross3 requires vec3");
    items[0] = rn_num(va[1] * vb[2] - va[2] * vb[1]);
    items[1] = rn_num(va[2] * vb[0] - va[0] * vb[2]);
    items[2] = rn_num(va[0] * vb[1] - va[1] * vb[0]);
    return rn_list_of(3, items);
}
static RnVal rn_norm3(RnVal a) {
    double va[3], mag;
    RnVal items[3];
    rn_require_vec3(a, va, "norm3 requires vec3");
    mag = sqrt(va[0] * va[0] + va[1] * va[1] + va[2] * va[2]);
    if (mag == 0.0) {
        items[0] = rn_num(0.0); items[1] = rn_num(0.0); items[2] = rn_num(0.0);
    } else {
        items[0] = rn_num(va[0] / mag); items[1] = rn_num(va[1] / mag); items[2] = rn_num(va[2] / mag);
    }
    return rn_list_of(3, items);
}
static RnVal rn_dist3(RnVal a, RnVal b) {
    double va[3], vb[3], dx, dy, dz;
    rn_require_vec3(a, va, "dist3 requires vec3");
    rn_require_vec3(b, vb, "dist3 requires vec3");
    dx = va[0] - vb[0]; dy = va[1] - vb[1]; dz = va[2] - vb[2];
    return rn_num(sqrt(dx * dx + dy * dy + dz * dz));
}

static RnVal rn_exit(RnVal v) {
    int code = (v.kind == RN_NUM && isfinite(v.num)) ? (int)v.num : 0;
    rn_arena_free();
    exit(code);
    return rn_null();
}

static RnVal rn_neg(RnVal v) { return rn_num(-v.num); }

static RnVal rn_add(RnVal a, RnVal b) {
    if (a.kind == RN_NUM && b.kind == RN_NUM) return rn_num(a.num + b.num);
    if (a.kind == RN_LIST && b.kind == RN_LIST && a.list && b.list) {
        RnVal out = rn_list_new(a.list->len + b.list->len);
        for (size_t i = 0; i < a.list->len; i++) rn_list_push_mut(&out, a.list->items[i]);
        for (size_t i = 0; i < b.list->len; i++) rn_list_push_mut(&out, b.list->items[i]);
        return out;
    }
    if (a.kind == RN_STR || b.kind == RN_STR) {
        char *sa = rn_format_owned(a);
        char *sb = rn_format_owned(b);
        size_t la = strlen(sa), lb = strlen(sb);
        char *res = (char *)rn_arena_alloc(la + lb + 1);
        memcpy(res, sa, la);
        memcpy(res + la, sb, lb + 1);
        free(sa);
        free(sb);
        return rn_str_lit(res);
    }
    rn_fatal("incompatible types for '+'");
    return rn_null();
}

static RnVal rn_sub(RnVal a, RnVal b) { return rn_num(a.num - b.num); }
static RnVal rn_mul(RnVal a, RnVal b) { return rn_num(a.num * b.num); }
static RnVal rn_div(RnVal a, RnVal b) {
    if (b.num == 0.0) rn_fatal("division by zero");
    return rn_num(a.num / b.num);
}
static RnVal rn_mod(RnVal a, RnVal b) {
    if (b.num == 0.0) rn_fatal("modulo by zero");
    return rn_num(fmod(a.num, b.num));
}

static int rn_values_eq(RnVal a, RnVal b) {
    if (a.kind != b.kind) return 0;
    switch (a.kind) {
        case RN_NULL: return 1;
        case RN_BOOL: return a.boolean == b.boolean;
        case RN_NUM:  return fabs(a.num - b.num) < 1e-12;
        case RN_STR:  return strcmp(a.str ? a.str : "", b.str ? b.str : "") == 0;
        case RN_LIST:
            if (!a.list || !b.list || a.list->len != b.list->len) return 0;
            for (size_t i = 0; i < a.list->len; i++) {
                if (!rn_values_eq(a.list->items[i], b.list->items[i])) return 0;
            }
            return 1;
        case RN_MAP:
            if (!a.map || !b.map || a.map->len != b.map->len) return 0;
            for (size_t i = 0; i < a.map->len; i++) {
                int found = 0;
                for (size_t j = 0; j < b.map->len; j++) {
                    if (strcmp(a.map->entries[i].key, b.map->entries[j].key) == 0 &&
                        rn_values_eq(*(a.map->entries[i].val), *(b.map->entries[j].val))) {
                        found = 1;
                        break;
                    }
                }
                if (!found) return 0;
            }
            return 1;
    }
    return 0;
}

static RnVal rn_eq(RnVal a, RnVal b)  { return rn_bool(rn_values_eq(a, b)); }
static RnVal rn_neq(RnVal a, RnVal b) { return rn_bool(!rn_values_eq(a, b)); }
static RnVal rn_lt(RnVal a, RnVal b)  { return (a.kind == RN_STR && b.kind == RN_STR) ? rn_bool(strcmp(a.str, b.str) < 0) : rn_bool(a.num < b.num); }
static RnVal rn_lte(RnVal a, RnVal b) { return (a.kind == RN_STR && b.kind == RN_STR) ? rn_bool(strcmp(a.str, b.str) <= 0) : rn_bool(a.num <= b.num); }
static RnVal rn_gt(RnVal a, RnVal b)  { return (a.kind == RN_STR && b.kind == RN_STR) ? rn_bool(strcmp(a.str, b.str) > 0) : rn_bool(a.num > b.num); }
static RnVal rn_gte(RnVal a, RnVal b) { return (a.kind == RN_STR && b.kind == RN_STR) ? rn_bool(strcmp(a.str, b.str) >= 0) : rn_bool(a.num >= b.num); }
"#;
