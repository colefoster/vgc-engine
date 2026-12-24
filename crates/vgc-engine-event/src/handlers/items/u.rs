//! Handlers on items, and on their conditions: U.

use super::super::prelude::*;

/// Sun or rain is up: the holder's `WeatherChange` handlers run again.
fn weather_again(b: &mut Battle, p: P) {
    if matches!(b.effective_weather(), cn::SUNNYDAY | cn::RAINDANCE | cn::DESOLATELAND | cn::PRIMORDIALSEA) {
        b.run_event(ev::WEATHER_CHANGE, p, p, b.effect, Val::U);
    }
}
//= 4d270f4e item:utilityumbrella.onStart
pub fn utilityumbrella_start(b: &mut Battle, a: &Args) -> Val {
    if b.ignoring_item(a.target) {
        weather_again(b, a.target);
    }
    Val::U
}
//= 80fbc191 item:utilityumbrella.onUpdate
/// `d[0]`: `effectState.inactive`.
pub fn utilityumbrella_update(b: &mut Battle, a: &Args) -> Val {
    if b.st().d[0] != 0 {
        b.stm().d[0] = 0;
        weather_again(b, a.target);
    }
    Val::U
}
//= 8a612c7c item:utilityumbrella.onEnd
pub fn utilityumbrella_end(b: &mut Battle, a: &Args) -> Val {
    weather_again(b, a.target);
    b.stm().d[0] = 1;
    Val::U
}
