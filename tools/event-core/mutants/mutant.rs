//! Which mutant is on. Put into a mutated copy of the crate by `tools/event-core/mutants.cjs`; never part of the engine.

use std::ops::{Add, Div, Mul, Sub};
use std::sync::atomic::{AtomicU8, AtomicU32, Ordering::Relaxed};

/// More places than the source has.
pub const MAX: usize = 1 << 16;
pub const RECORD: u32 = u32::MAX;
pub static ACTIVE: AtomicU32 = AtomicU32::new(0);
pub static SEEN: [AtomicU8; MAX] = [const { AtomicU8::new(0) }; MAX];

#[inline]
pub fn on(n: u32) -> bool {
    let a = ACTIVE.load(Relaxed);
    if a == RECORD {
        SEEN[n as usize].store(1, Relaxed);
    }
    a == n
}
pub fn lt<T: PartialOrd + ?Sized>(n: u32, a: &T, b: &T) -> bool {
    if on(n) { a <= b } else { a < b }
}
pub fn le<T: PartialOrd + ?Sized>(n: u32, a: &T, b: &T) -> bool {
    if on(n) { a < b } else { a <= b }
}
pub fn gt<T: PartialOrd + ?Sized>(n: u32, a: &T, b: &T) -> bool {
    if on(n) { a >= b } else { a > b }
}
pub fn ge<T: PartialOrd + ?Sized>(n: u32, a: &T, b: &T) -> bool {
    if on(n) { a > b } else { a >= b }
}
pub fn eq<T: PartialEq + ?Sized>(n: u32, a: &T, b: &T) -> bool {
    on(n) != (a == b)
}
pub fn ne<T: PartialEq + ?Sized>(n: u32, a: &T, b: &T) -> bool {
    on(n) != (a != b)
}
pub fn add<T: Add<Output = T> + Sub<Output = T>>(n: u32, a: T, b: T) -> T {
    if on(n) { a - b } else { a + b }
}
pub fn sub<T: Add<Output = T> + Sub<Output = T>>(n: u32, a: T, b: T) -> T {
    if on(n) { a + b } else { a - b }
}
pub fn mul<T: Mul<Output = T> + Div<Output = T>>(n: u32, a: T, b: T) -> T {
    if on(n) { a / b } else { a * b }
}
pub fn div<T: Mul<Output = T> + Div<Output = T>>(n: u32, a: T, b: T) -> T {
    if on(n) { a * b } else { a / b }
}
pub fn min<T: PartialOrd>(n: u32, a: T, b: T) -> T {
    if (a < b) != on(n) { a } else { b }
}
pub fn max<T: PartialOrd>(n: u32, a: T, b: T) -> T {
    if (a > b) != on(n) { a } else { b }
}
/// `floor` for the others, `ceil` for `floor`.
pub fn round(n: u32, x: f64, how: char) -> f64 {
    match (how, on(n)) {
        ('f', false) | ('c', true) | ('r', true) => x.floor(),
        ('c', false) | ('f', true) | ('t', true) => x.ceil(),
        ('t', false) => x.trunc(),
        _ => x.round(),
    }
}
