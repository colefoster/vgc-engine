//! Collects the handler marks (`//= hash effect.callback` above a `pub fn`) into the registry.

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::{env, fs};

fn files(dir: &Path, out: &mut Vec<PathBuf>) {
    println!("cargo:rerun-if-changed={}", dir.display());
    for e in fs::read_dir(dir).expect("handlers") {
        let p = e.expect("entry").path();
        if p.is_dir() {
            files(&p, out);
        } else if p.extension().is_some_and(|x| x == "rs") {
            out.push(p);
        }
    }
}

fn main() {
    let root = PathBuf::from(env::var("CARGO_MANIFEST_DIR").expect("cargo")).join("src/handlers");
    let mut all = Vec::new();
    files(&root, &mut all);
    all.sort();
    let mut found: BTreeMap<u32, String> = BTreeMap::new();
    for f in &all {
        println!("cargo:rerun-if-changed={}", f.display());
        let module = f.strip_prefix(&root).expect("inside").with_extension("");
        let module: Vec<_> = module.iter().map(|x| x.to_str().expect("utf-8")).filter(|x| *x != "mod").collect();
        let text = fs::read_to_string(f).expect("a handler file");
        let mut marks: Vec<u32> = Vec::new();
        for (i, l) in text.lines().enumerate() {
            let at = || format!("{}:{}", f.display(), i + 1);
            if let Some(m) = l.strip_prefix("//= ") {
                let h = m.split(' ').next().unwrap_or("");
                assert!(h.len() == 8, "{}: a mark is `//= ` and eight hex digits", at());
                marks.push(u32::from_str_radix(h, 16).unwrap_or_else(|_| panic!("{}: {h} is no hash", at())));
            } else if let Some(d) = l.strip_prefix("pub fn ") {
                let name = d.split(['(', '<']).next().unwrap_or("");
                for h in marks.drain(..) {
                    let path = format!("crate::handlers::{}::{name}", module.join("::"));
                    if let Some(old) = found.insert(h, path) {
                        panic!("{}: {h:08x} is already ported by {old}", at());
                    }
                }
            } else {
                assert!(marks.is_empty() || l.starts_with("//") || l.starts_with("#["), "{}: a mark must stand above its `pub fn`", at());
            }
        }
        assert!(marks.is_empty(), "{}: a mark without a function", f.display());
    }
    let body: String = found.iter().map(|(h, p)| format!("    (0x{h:08x}, {p}),\n")).collect();
    let out = PathBuf::from(env::var("OUT_DIR").expect("cargo")).join("registry.rs");
    fs::write(out, format!("&[\n{body}]\n")).expect("write the registry");
}
