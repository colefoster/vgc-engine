//! Writes every one-place mutant of a source folder into one copy of it, each behind `crate::mutant::on(N)`, so that one
//! build holds them all. `mutants.cjs` drives it.
//!
//!     mutants SRC OUT LIST [SKIP]     SRC and OUT: folders of .rs files; LIST: `id file line op function before`;
//!                                     SKIP: `file:line` places, one a line, that did not compile

use proc_macro2::{LineColumn, Span};
use std::collections::HashSet;
use std::fmt::Write as _;
use std::path::Path;
use syn::parse::{Parse, ParseStream};
use syn::spanned::Spanned;
use syn::visit::{self, Visit};
use syn::*;

struct File<'a> {
    text: &'a str,
    lines: Vec<usize>,
    /// (at, order, text): what goes in front of byte `at`. Ends come before starts, inner ends before outer ones.
    cuts: Vec<(usize, usize, i64, String)>,
    file: &'a str,
    func: Vec<String>,
    skip: &'a HashSet<String>,
    next: &'a mut u32,
    list: &'a mut String,
    n: i64,
}

/// `matches!(x, pattern if guard)`.
struct Matches {
    x: Expr,
    pat: Pat,
    guard: Option<Expr>,
}
impl Parse for Matches {
    fn parse(s: ParseStream) -> Result<Self> {
        let x = s.parse()?;
        s.parse::<Token![,]>()?;
        let pat = Pat::parse_multi_with_leading_vert(s)?;
        let guard = if s.parse::<Option<Token![if]>>()?.is_some() { Some(s.parse()?) } else { None };
        s.parse::<Option<Token![,]>>()?;
        Ok(Matches { x, pat, guard })
    }
}
struct Args(punctuated::Punctuated<Expr, Token![,]>);
impl Parse for Args {
    fn parse(s: ParseStream) -> Result<Self> {
        Ok(Args(punctuated::Punctuated::parse_terminated(s)?))
    }
}

impl File<'_> {
    fn at(&self, p: LineColumn) -> usize {
        let start = self.lines[p.line - 1];
        start + self.text[start..].char_indices().nth(p.column).map_or(self.text.len() - start, |x| x.0)
    }
    fn range(&self, s: Span) -> (usize, usize) {
        (self.at(s.start()), self.at(s.end()))
    }
    fn src(&self, s: Span) -> &str {
        let (a, b) = self.range(s);
        &self.text[a..b]
    }
    fn mutant(&mut self, s: Span, op: &str) -> Option<u32> {
        let line = s.start().line;
        if self.skip.contains(&format!("{}:{line}:{op}", self.file)) || self.skip.contains(&format!("{}:{line}", self.file)) {
            return None;
        }
        *self.next += 1;
        let before: String = self.src(s).split_whitespace().collect::<Vec<_>>().join(" ").chars().take(110).collect();
        let _ = writeln!(self.list, "{}\t{}\t{line}\t{op}\t{}\t{before}", self.next, self.file, self.func.last().map_or("-", |f| f));
        Some(*self.next)
    }
    /// `before` + the text of `s` + `after`. Outer pairs are made before the pairs inside them.
    fn wrap(&mut self, s: Span, before: String, after: String) {
        let (a, b) = self.range(s);
        self.n += 1;
        self.cuts.push((a, 1, self.n, before));
        self.cuts.push((b, 0, -self.n, after));
    }
    fn replace(&mut self, s: Span, with: String) {
        let (a, b) = self.range(s);
        self.n += 1;
        self.cuts.push((a, 2, self.n, format!("\0{}\0{with}", b - a)));
    }
    fn either(&mut self, s: Span, op: &str, other: String) {
        if let Some(n) = self.mutant(s, op) {
            self.wrap(s, format!("(if crate::mutant::on({n}) {{ {other} }} else {{ "), " })".into());
        }
    }
    fn call2(&mut self, whole: Span, l: Span, op: Span, r: Span, name: &str, f: &str, by_ref: bool) {
        let Some(n) = self.mutant(whole, name) else { return };
        let (a, z) = if by_ref { ("&(", ")") } else { ("(", ")") };
        self.wrap(whole, format!("crate::mutant::{f}({n}, "), ")".into());
        self.wrap(l, a.into(), z.into());
        self.replace(op, ",".into());
        self.wrap(r, a.into(), z.into());
    }
    fn has_let(e: &Expr) -> bool {
        match e {
            Expr::Let(_) => true,
            Expr::Binary(b) => Self::has_let(&b.left) || Self::has_let(&b.right),
            _ => false,
        }
    }
}

impl<'a> Visit<'a> for File<'_> {
    fn visit_item_const(&mut self, _: &'a ItemConst) {}
    fn visit_impl_item_const(&mut self, _: &'a ImplItemConst) {}
    fn visit_item_static(&mut self, _: &'a ItemStatic) {}
    fn visit_item_enum(&mut self, _: &'a ItemEnum) {}
    fn visit_item_macro(&mut self, _: &'a ItemMacro) {}
    fn visit_type(&mut self, _: &'a Type) {}
    fn visit_pat(&mut self, _: &'a Pat) {}
    fn visit_attribute(&mut self, _: &'a Attribute) {}
    fn visit_generic_argument(&mut self, _: &'a GenericArgument) {}
    fn visit_item_fn(&mut self, f: &'a ItemFn) {
        if f.sig.constness.is_none() {
            self.func.push(f.sig.ident.to_string());
            visit::visit_item_fn(self, f);
            self.func.pop();
        }
    }
    fn visit_impl_item_fn(&mut self, f: &'a ImplItemFn) {
        if f.sig.constness.is_none() {
            self.func.push(f.sig.ident.to_string());
            visit::visit_impl_item_fn(self, f);
            self.func.pop();
        }
    }
    fn visit_expr_repeat(&mut self, e: &'a ExprRepeat) {
        self.visit_expr(&e.expr);
    }
    fn visit_arm(&mut self, a: &'a Arm) {
        if let Some((_, g)) = &a.guard {
            self.visit_expr(g);
        }
        self.visit_expr(&a.body);
    }
    fn visit_stmt(&mut self, s: &'a Stmt) {
        let drop = match s {
            Stmt::Expr(Expr::MethodCall(_) | Expr::Call(_) | Expr::Assign(_), Some(_)) => true,
            Stmt::Expr(Expr::Binary(b), Some(_)) => {
                matches!(b.op, BinOp::AddAssign(_) | BinOp::SubAssign(_) | BinOp::MulAssign(_) | BinOp::DivAssign(_) | BinOp::BitOrAssign(_) | BinOp::BitAndAssign(_))
            }
            Stmt::Macro(m) => m.mac.path.is_ident("add"),
            _ => false,
        };
        if drop && let Some(n) = self.mutant(s.span(), "drop") {
            self.wrap(s.span(), format!("if !crate::mutant::on({n}) {{ "), " }".into());
        }
        visit::visit_stmt(self, s);
    }
    fn visit_expr_if(&mut self, e: &'a ExprIf) {
        let last = e.then_branch.stmts.last();
        let out = matches!(last, Some(Stmt::Expr(Expr::Return(_) | Expr::Continue(_) | Expr::Break(_), _)));
        let op = if out && e.else_branch.is_none() { "no-return" } else { "never" };
        if let Some(n) = self.mutant(e.cond.span(), op) {
            let or = matches!(&*e.cond, Expr::Binary(ExprBinary { op: BinOp::Or(_), .. }) | Expr::Closure(_));
            let (a, z) = if or { ("(", ")") } else { ("", "") };
            self.wrap(e.cond.span(), a.into(), format!("{z} && !crate::mutant::on({n})"));
        }
        if !Self::has_let(&e.cond)
            && !out
            && let Some(n) = self.mutant(e.cond.span(), "always")
        {
            self.wrap(e.cond.span(), format!("(crate::mutant::on({n}) || ("), "))".into());
        }
        visit::visit_expr_if(self, e);
    }
    fn visit_expr_assign(&mut self, e: &'a ExprAssign) {
        if let Expr::Index(i) = &*e.left {
            self.visit_expr(&i.index);
        }
        self.visit_expr(&e.right);
    }
    fn visit_expr_field(&mut self, e: &'a ExprField) {
        if let (Expr::Path(p), Member::Named(f)) = (&*e.base, &e.member)
            && p.path.is_ident("a")
            && (f == "target" || f == "source")
        {
            self.either(e.span(), "swap", if f == "target" { "a.source" } else { "a.target" }.into());
        }
        visit::visit_expr_field(self, e);
    }
    fn visit_expr_reference(&mut self, e: &'a ExprReference) {
        if e.mutability.is_none() {
            visit::visit_expr_reference(self, e);
        }
    }
    fn visit_expr_lit(&mut self, e: &'a ExprLit) {
        let s = e.span();
        match &e.lit {
            Lit::Int(i) => {
                if let Ok(v) = i.base10_parse::<u64>() {
                    self.either(s, "literal", format!("{}{}", if v == 255 { 254 } else { v + 1 }, i.suffix()));
                }
            }
            Lit::Float(f) => {
                if let Ok(v) = f.base10_parse::<f64>() {
                    self.either(s, "literal", format!("{:?}{}", v + 1.0, f.suffix()));
                }
            }
            Lit::Bool(b) => self.either(s, "bool", (!b.value).to_string()),
            _ => {}
        }
    }
    fn visit_expr_path(&mut self, e: &'a ExprPath) {
        let p = self.src(e.span()).to_string();
        let to = match p.as_str() {
            "Val::F" => "Val::Null",
            "Val::Null" => "Val::F",
            "Val::U" => "Val::F",
            "Val::T" => "Val::U",
            "Val::ZERO" => "Val::F",
            "Val::NotFail" => "Val::F",
            _ => return,
        };
        self.either(e.span(), "value", to.into());
    }
    fn visit_expr_call(&mut self, e: &'a ExprCall) {
        // Not the function itself: `Val::N(..)`.
        for x in &e.args {
            self.visit_expr(x);
        }
    }
    fn visit_expr_method_call(&mut self, e: &'a ExprMethodCall) {
        let m = e.method.to_string();
        if matches!(m.as_str(), "floor" | "ceil" | "trunc" | "round") && e.args.is_empty() {
            if let Some(n) = self.mutant(e.span(), "round") {
                let (_, r) = self.range(e.receiver.span());
                let end = self.at(e.span().end());
                self.wrap(e.span(), format!("crate::mutant::round({n}, "), ")".into());
                self.n += 1;
                self.cuts.push((r, 2, self.n, format!("\0{}\0, '{}'", end - r, &m[..1])));
            }
        } else if matches!(m.as_str(), "min" | "max") && e.args.len() == 1 {
            if let Some(n) = self.mutant(e.span(), "min-max") {
                let (_, r) = self.range(e.receiver.span());
                let a = self.at(e.args[0].span().start());
                self.wrap(e.span(), format!("crate::mutant::{m}({n}, "), "".into());
                self.n += 1;
                self.cuts.push((r, 2, self.n, format!("\0{}\0, ", a - r)));
            }
        }
        self.visit_expr(&e.receiver);
        for x in &e.args {
            self.visit_expr(x);
        }
    }
    fn visit_expr_binary(&mut self, e: &'a ExprBinary) {
        let (w, l, r, o) = (e.span(), e.left.span(), e.right.span(), e.op.span());
        match e.op {
            BinOp::Lt(_) => self.call2(w, l, o, r, "< to <=", "lt", true),
            BinOp::Le(_) => self.call2(w, l, o, r, "<= to <", "le", true),
            BinOp::Gt(_) => self.call2(w, l, o, r, "> to >=", "gt", true),
            BinOp::Ge(_) => self.call2(w, l, o, r, ">= to >", "ge", true),
            BinOp::Eq(_) => self.call2(w, l, o, r, "== to !=", "eq", true),
            BinOp::Ne(_) => self.call2(w, l, o, r, "!= to ==", "ne", true),
            BinOp::Add(_) => self.call2(w, l, o, r, "+ to -", "add", false),
            BinOp::Sub(_) => self.call2(w, l, o, r, "- to +", "sub", false),
            BinOp::Mul(_) => self.call2(w, l, o, r, "* to /", "mul", false),
            BinOp::Div(_) => self.call2(w, l, o, r, "/ to *", "div", false),
            BinOp::And(_) | BinOp::Or(_) if !Self::has_let(&Expr::Binary(e.clone())) => {
                let and = matches!(e.op, BinOp::And(_));
                // Leaving out one side of it. `a && b` is `(a || on(n)) && (b || on(m))`.
                for (side, s) in [("no-left", l), ("no-right", r)] {
                    if let Some(n) = self.mutant(w, side) {
                        if and {
                            self.wrap(s, format!("(crate::mutant::on({n}) || ("), "))".into());
                        } else {
                            self.wrap(s, format!("(!crate::mutant::on({n}) && ("), "))".into());
                        }
                    }
                }
            }
            BinOp::AddAssign(_) | BinOp::SubAssign(_) | BinOp::MulAssign(_) | BinOp::DivAssign(_) => {
                self.visit_expr(&e.right);
                return;
            }
            _ => {}
        }
        visit::visit_expr_binary(self, e);
    }
    fn visit_macro(&mut self, m: &'a Macro) {
        if m.path.is_ident("matches") {
            let Ok(x) = m.parse_body::<Matches>() else { return };
            let scrutinee = self.src(x.x.span()).to_string();
            let cases: Vec<Span> = match &x.pat {
                Pat::Or(o) => o.cases.iter().map(|c| c.span()).collect(),
                p => vec![p.span()],
            };
            let mut add = String::new();
            if cases.len() > 1 {
                for c in cases {
                    if let Some(n) = self.mutant(c, "no-case") {
                        let c = self.src(c).to_string();
                        let _ = write!(add, " && !(crate::mutant::on({n}) && matches!({scrutinee}, {c}))");
                    }
                }
            }
            if !add.is_empty() {
                let (a, z, s) = match &x.guard {
                    Some(g) => ("(", format!("){add}"), g.span()),
                    None => ("", format!(" if true{add}"), x.pat.span()),
                };
                self.wrap(s, a.into(), z);
            }
            // The nodes live only as long as `x`, and nothing here keeps them.
            let x: &'static Matches = Box::leak(Box::new(x));
            self.visit_expr(&x.x);
            if let Some(g) = &x.guard {
                self.visit_expr(g);
            }
        } else if m.path.is_ident("add")
            && let Ok(x) = m.parse_body::<Args>()
        {
            let x: &'static Args = Box::leak(Box::new(x));
            for e in x.0.iter().skip(2) {
                if !matches!(e, Expr::Assign(_)) {
                    self.visit_expr(e);
                }
            }
        }
    }
}

fn render(text: &str, mut cuts: Vec<(usize, usize, i64, String)>) -> String {
    cuts.sort_by(|a, b| (a.0, a.1, a.2).cmp(&(b.0, b.1, b.2)));
    let (mut out, mut at) = (String::new(), 0);
    for (p, _, _, s) in cuts {
        if p > at {
            out.push_str(&text[at..p]);
            at = p;
        }
        if let Some(r) = s.strip_prefix('\0') {
            let (len, with) = r.split_once('\0').unwrap();
            out.push_str(with);
            // Keep the line count.
            out.push_str(&"\n".repeat(text[p..p + len.parse::<usize>().unwrap()].matches('\n').count()));
            at = p + len.parse::<usize>().unwrap();
        } else {
            out.push_str(&s);
        }
    }
    out.push_str(&text[at..]);
    out
}

fn walk(root: &Path, dir: &Path, files: &mut Vec<String>) {
    let mut all: Vec<_> = std::fs::read_dir(dir).unwrap().map(|e| e.unwrap().path()).collect();
    all.sort();
    for p in all {
        if p.is_dir() {
            walk(root, &p, files);
        } else if p.extension().is_some_and(|e| e == "rs") {
            files.push(p.strip_prefix(root).unwrap().to_string_lossy().into_owned());
        }
    }
}

fn main() {
    let arg: Vec<String> = std::env::args().collect();
    let (src, out) = (Path::new(&arg[1]), Path::new(&arg[2]));
    let skip: HashSet<String> = arg.get(4).and_then(|f| std::fs::read_to_string(f).ok()).unwrap_or_default().lines().map(String::from).collect();
    let mut files = Vec::new();
    walk(src, src, &mut files);
    let (mut next, mut list) = (0, String::new());
    // Tables, and what runs once when the data loads.
    const LEAVE: [&str; 7] = ["ids.rs", "dex.rs", "lib.rs", "gens/gen1.rs", "gens/gen2.rs", "stream.rs", "prng.rs"];
    for f in files.iter().filter(|f| !LEAVE.contains(&f.as_str()) && !f.ends_with("mutant.rs")) {
        let text = std::fs::read_to_string(src.join(f)).unwrap();
        let tree = syn::parse_file(&text).unwrap_or_else(|e| panic!("{f}: {e}"));
        let tree: &'static syn::File = Box::leak(Box::new(tree));
        let lines = std::iter::once(0).chain(text.match_indices('\n').map(|x| x.0 + 1)).collect();
        let mut v = File { text: &text, lines, cuts: Vec::new(), file: f, func: Vec::new(), skip: &skip, next: &mut next, list: &mut list, n: 0 };
        v.visit_file(tree);
        let cuts = v.cuts;
        std::fs::write(out.join(f), render(&text, cuts)).unwrap();
    }
    std::fs::write(&arg[3], list).unwrap();
    println!("{next} mutants");
}
