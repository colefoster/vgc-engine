//! The move lists of King's Rock and Razor Fang (gens 2-4) are Showdown's: `tools/event-core/move-lists.cjs` writes them.

use std::collections::BTreeSet;

#[test]
fn flinch_items_list_showdowns_moves() {
    let source = include_str!("../src/handlers/items/k.rs");
    let mut lists = 0;
    for line in include_str!("move-lists.txt").lines() {
        let mut words = line.split(' ');
        let (name, what) = (words.next().unwrap(), words.next().unwrap());
        let showdown: BTreeSet<String> = words.map(str::to_owned).collect();
        let body = source.split(&format!("pub fn {name}(")).nth(1).expect(name);
        let body = &body[..body.find("if affected").expect("a list")];
        let ours: BTreeSet<String> =
            body.split("mv::").skip(1).map(|m| m.chars().take_while(char::is_ascii_alphanumeric).collect::<String>().to_lowercase()).collect();
        assert_eq!(ours, showdown, "{what}");
        lists += 1;
    }
    assert_eq!(lists, 4);
}
