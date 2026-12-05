//! Accepted Source post inputs. The sole Game/road owners and genuine Ground
//! provide recipes; the shared renderer evaluates the same Native post math.
use anyhow::{Result, ensure};
use sop_core::{
    driving::Car,
    play::{Game, Ground, View},
};
use sop_render::source_post::{NearestOthers, PostBox, PostOther, PostScene, PostSettings};
use std::mem::size_of;
#[derive(Clone, Copy, serde::Serialize)]
struct Accepted {
    epoch: u64,
    elapsed: f64,
    offered: u32,
    scene: PostScene,
}
#[derive(Default)]
pub(crate) struct Picture {
    accepted: Option<Accepted>,
    waiting: bool,
}
/// Actual cached current, synchronous candidate, selection and returned scene
/// overlap. No per-frame heap allocation or World/actor ownership is introduced.
pub(crate) const CPU_BYTES: usize = size_of::<Picture>()
    + size_of::<Accepted>()
    + size_of::<NearestOthers>()
    + size_of::<PostScene>()+size_of::<Request>();
const _: () = assert!(CPU_BYTES <= 4096);
/// Canonical caught Source preferences/query, resolved before any GPU allocation.
#[derive(Clone,Copy,Debug,Default,serde::Serialize)]
pub(crate) struct Request{pub asked:Option<u8>,pub level:u8}
impl Request{
    pub fn from_source(store:&impl sop_app::persistence::Storage,query:Option<&str>)->Self{
        let asked=query.map(|q|match q{"off"=>0,"1"=>1,"2"=>2,"3"=>3,_=>2});
        let prefs=sop_app::persistence::graphics::GraphicsPrefs::load(store);
        Self{asked,level:asked.unwrap_or(prefs.drawn().ao)}
    }
}

pub(crate) struct Owners<'a> {
    pub owner: Option<&'a crate::van::Owner>,
    pub city: Option<&'a crate::traffic::City>,
}
pub(crate) struct Context {
    pub epoch: u64,
    pub night: f64,
    pub wet: f64,
}
fn body(world: &impl Ground, c: &Car) -> Option<PostBox> {
    if !world.ready(c.x, c.y) {
        return None;
    }
    let h = world.height(c.x, c.y);
    if !h.is_finite() {
        return None;
    }
    let d = c.dimensions();
    Some(PostBox::from_map(
        c.x, c.y, h, d.length, d.width, d.height, c.h,
    ))
}
impl Picture {
    pub fn clear(&mut self) {
        self.accepted = None;
        self.waiting = false;
    }
    /// Call only after the actual complete body/Traffic picture is accepted.
    /// Unknown selected support holds the previous screen/recipe; no empty or
    /// guessed floor is published. Held Source prefixes do not call this.
    pub fn accept(
        &mut self,
        game: &Game,
        world: &impl Ground,
        owners: Owners<'_>,
        settings: PostSettings,
        context: Context,
    ) -> Result<bool> {
        ensure!(
            context.night.is_finite() && context.wet.is_finite() && game.elapsed.is_finite(),
            "Source post accepted context"
        );
        ensure!(
            owners.city.is_none() || owners.owner.is_some(),
            "Source post Traffic/linear owner"
        );
        let blur = if settings.on() {
            settings.blur_share(game.driving, game.view != View::Overhead, game.car.speed())
        } else {
            0.
        };
        let mut scene = PostScene::still(context.night, context.wet);
        let mut near = NearestOthers::default();
        if blur > 0.001 {
            let me = &game.car;
            let Some(player) = body(world, me) else {
                self.waiting = true;
                return Ok(false);
            };
            let mine = owners
                .owner
                .and_then(|o| o.player.city_id())
                .map(|id| id.encoded());
            let mut offer = |key: Option<u64>, c: &Car| -> std::result::Result<(), ()> {
                if std::ptr::eq(c, me) || (key.is_some() && key == mine) {
                    return Ok(());
                }
                near.try_offer_keyed(key, c.x - me.x, c.y - me.y, c.vx, c.vy, || {
                    Ok(PostOther {
                        body: body(world, c).ok_or(())?,
                        going: [c.vx, 0., -c.vy],
                    })
                })
            };
            // Source allCars order: parked Original/loose, then actual Traffic
            // (including admitted cycles). No renderer-class reordering.
            let complete = (|| -> std::result::Result<(), ()> {
                if let Some(owner) = owners.owner {
                    if let Some(parked) = owner.player.parked() {
                        offer(None, &parked.car)?;
                    }
                    for row in owner.motion.loose() {
                        let v = row.vehicle();
                        offer(Some(v.id().encoded()), &v.car)?;
                    }
                }
                if let Some(city) = owners.city {
                    for row in city.runtime.traffic.agents() {
                        let v = row.vehicle();
                        offer(Some(v.id().encoded()), &v.car)?;
                    }
                }
                Ok(())
            })();
            if complete.is_err() {
                self.waiting = true;
                return Ok(false);
            }
            scene = PostScene::driving(
                context.night,
                context.wet,
                blur,
                player,
                me.speed(),
                near.others(),
            );
        }
        self.accepted = Some(Accepted {
            epoch: context.epoch,
            elapsed: game.elapsed,
            offered: near.offered(),
            scene,
        });
        self.waiting = false;
        Ok(true)
    }
    pub fn scene(&self) -> Option<&PostScene> {
        self.accepted.as_ref().map(|a| &a.scene)
    }
    pub fn status(&self) -> serde_json::Value {
        serde_json::json!({"accepted":self.accepted,"waiting_for_ground":self.waiting,"cpu_bytes":CPU_BYTES})
    }
}

/// The existing JS AbortController owns this real signal. Read it through
/// already-enabled js-sys rather than widening web-sys features or a scheduler.
pub(crate) fn cancelled(signal:Option<&js_sys::Object>)->Result<bool>{
    let Some(signal)=signal else{return Ok(false);};
    let value=js_sys::Reflect::get(signal,&wasm_bindgen::JsValue::from_str("aborted"))
        .map_err(|_|anyhow::anyhow!("Source shading cancellation signal unavailable"))?;
    value.as_bool().ok_or_else(||anyhow::anyhow!("invalid Source shading cancellation signal"))
}
