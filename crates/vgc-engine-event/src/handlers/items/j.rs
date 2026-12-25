//! Handlers on items, and on their conditions: J.

use super::super::prelude::*;

//= 4d6e9525 item:jabocaberry.onDamagingHit
pub fn jabocaberry_damaging_hit(b: &mut Battle, a: &Args) -> Val {
    retaliation_berry(b, a, Cat::Physical)
}
//= 07c54d7d item:jabocaberry.onDamagingHit
pub fn jabocaberry_damaging_hit_g6(b: &mut Battle, a: &Args) -> Val {
    retaliation_berry_g6(b, a, Cat::Physical)
}
