//! The input log keeps a locked choice as the player sent it (sim/side.ts chooseMove
//! `originalChoice`, getChoice).
#![cfg(feature = "ps-rng")]
use vgc_engine_core::ps_stream::{BattleStream, StreamOptions};

#[test]
fn a_recharge_turn_is_logged_as_sent() {
    let mut s = BattleStream::new(StreamOptions::default());
    s.write(concat!(
        ">start {\"formatid\":\"gen9customgame\",\"seed\":[1,2,3,4]}\n",
        ">player p1 {\"name\":\"A\",\"team\":\"Porygon2|||trace|hyperbeam|||||||\"}\n",
        ">player p2 {\"name\":\"B\",\"team\":\"Blissey|||healer|sleeptalk||252,,,,,|||||\"}\n",
        ">p1 team 1\n>p2 team 1\n",
        ">p1 move 1\n>p2 move 1\n",
        ">p1 move 1\n>p2 move 1\n",
    ))
    .unwrap();
    let moves: Vec<&str> = s.input_log().iter().map(|l| l.as_str()).filter(|l| l.contains(" move ")).collect();
    assert_eq!(moves, [">p1 move hyperbeam", ">p2 move sleeptalk", ">p1 move recharge", ">p2 move sleeptalk"]);
}
