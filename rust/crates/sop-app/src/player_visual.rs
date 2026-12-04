//! Read-only ordinary player animation extraction shared by Native and Web.
use sop_core::play::Game;
use sop_world::models::avatar::AvatarAction;
pub fn action(game: &Game) -> AvatarAction<'_> {
    if game.driving {
        AvatarAction {
            name: "getin",
            time: sop_core::player::Clip::Getin.duration(),
            from: None,
            from_time: 0.,
            from_weight: 0.,
            looped: false,
            from_looped: false,
            blend: false,
            gait: 0.,
            phase: 0.,
            foot_down: 0.,
        }
    } else {
        let a = game.walker.animation;
        AvatarAction {
            name: a.name.as_str(),
            time: a.t,
            from: a.from.map(|c| c.as_str()),
            from_time: a.ft,
            from_weight: a.w,
            looped: a.name.looping(),
            from_looped: a.from.is_some_and(|c| c.looping()),
            blend: a.blend,
            gait: a.gait,
            phase: a.phase,
            foot_down: 0.,
        }
    }
}
