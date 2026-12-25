//! A battle core with Pokemon Showdown's own structure: `runEvent` over per-effect handlers, on data that
//! Showdown's Dex resolved for each generation. See docs/all-gens/proto-event.md.
#![forbid(unsafe_code)]

pub mod actions;
pub mod battle;
pub mod dex;
pub mod field;
pub mod formes;
pub mod gens;
pub mod handlers;
pub mod ids;
pub mod log;
pub mod pokemon;
pub mod prng;
pub mod queue;
pub mod request;
pub mod side;
pub mod state;
pub mod stream;
pub mod team;
pub mod val;
