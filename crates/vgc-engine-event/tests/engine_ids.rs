//! Ids that Showdown's engine code names itself belong to no handler, so nothing stops when the core lacks one.
//! `engine-ids.txt` (written by `tools/event-core/engine-ids.cjs --write`) lists them; each must be named in `src/`.

use std::collections::HashSet;
use std::path::Path;

fn read(dir: &Path, all: &mut String) {
    for e in std::fs::read_dir(dir).expect("src") {
        let p = e.unwrap().path();
        if p.is_dir() {
            read(&p, all);
        } else if p.extension().is_some_and(|x| x == "rs") && p.file_name().is_some_and(|n| n != "ids.rs") {
            all.push_str(&std::fs::read_to_string(&p).unwrap());
        }
    }
}
fn to_id(s: &str) -> String {
    s.chars().filter(char::is_ascii_alphanumeric).map(|c| c.to_ascii_lowercase()).collect()
}

#[test]
fn every_id_of_showdowns_engine_code_is_named() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR"));
    let mut src = String::new();
    read(&root.join("src"), &mut src);
    let mut named = HashSet::new();
    for l in src.lines() {
        // `cn::SUBSTITUTE`
        for k in ["mv::", "it::", "ab::", "cn::", "ru::"] {
            for (i, _) in l.match_indices(k) {
                let x: String = l[i + 4..].chars().take_while(|c| c.is_ascii_uppercase() || c.is_ascii_digit() || *c == '_').collect();
                named.insert(to_id(&x));
            }
        }
        // "Substitute"
        named.extend(l.split('"').skip(1).step_by(2).map(to_id));
    }
    let list = std::fs::read_to_string(root.join("tests/engine-ids.txt")).expect("engine-ids.txt");
    let ids: Vec<&str> = list.lines().filter(|l| !l.starts_with('#')).collect();
    assert!(ids.len() > 50, "only {} ids listed", ids.len());
    let missing: Vec<&&str> = ids.iter().filter(|l| !named.contains(l.split(' ').next().unwrap())).collect();
    assert!(missing.is_empty(), "in Showdown's engine code but not in this core: {missing:#?}");
}
