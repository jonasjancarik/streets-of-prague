//! Installed immutable standing pictures + separately named NativeKnown trunks.
use crate::{App, assets::Assets};
use anyhow::{Context, Result, ensure};
use sop_render::standing_trees::assets::Prepared;
use sop_world::models::standing_trees::PreparedTrees;
use std::sync::Arc;
mod wood;
pub use wood::{Wood, COLD_BYTES, NATIVE_HEADERS};
pub(super) use wood::CacheHandoff;
pub(super) use wood::adopt;
pub async fn prepare(
    renderer: &mut sop_render::Renderer,
    source: &mut Option<Arc<PreparedTrees>>,
    pixels: &mut Option<Arc<Prepared>>,
    wood: &mut Option<Wood>,
    cold: Option<sop_world::streaming::TemporaryCpu>,
    location: &str,
    samples: u32,
) -> Result<()> {
    if wood.is_none() {
        let credit=cold.context("Source treeWood cold CPU credit")?;
        ensure!(credit.bytes()>=COLD_BYTES,"Source treeWood complete cold CPU invoice");
        // The worker, including a detached/cancelled task, owns its loan until
        // its actual raw/decode buffers and unaccepted result have dropped.
        let (data,mut credit)=tokio::task::spawn_blocking(move||{
            let data=sop_world::models::standing_trees::wood::PreparedWood::prepare()?;
            Ok::<_,anyhow::Error>((data,credit))
        }).await??;
        let bytes=wood::retained_bytes(&data);
        ensure!(bytes<=credit.bytes(),"Source treeWood retained CPU invoice");
        // The decoder, raw JSON/payload and temporary metadata are gone here.
        credit.shrink_to(bytes)?;
        *wood=Some(Arc::new(wood::PaidWood{data:Arc::new(data),credit}));
    }
    if source.is_none() {
        *source =
            Some(tokio::task::spawn_blocking(|| PreparedTrees::prepare().map(Arc::new)).await??);
    }
    if pixels.is_none() {
        let assets = Assets::new(location)?;
        let leaves = assets.read_bounded("street-trees.webp", 370190).await?;
        let bark = assets.read_bounded("bark.webp", 113642).await?;
        *pixels = Some(
            tokio::task::spawn_blocking(move || Prepared::decode(&leaves, &bark).map(Arc::new))
                .await??,
        );
    }
    renderer
        .prepare_standing_trees(
            source.as_ref().unwrap().clone(),
            wood.as_ref().unwrap().data.clone(),
            pixels.as_ref().unwrap(),
            samples,
        )
        .await
}
impl App {
    pub(super) fn standing_tree_cut(&self) -> Result<Option<[f32; 4]>> {
        Ok(self.source_cutaway_picture().cut_option())
    }
    /// The same accepted Source CUT as facades/decks, including the Eye exception.
    pub(super) fn update_standing_trees(&mut self, cut: Option<[f32; 4]>) -> Result<()> {
        let result=self.update_standing_tree_canopy(cut,self.graphics_settings.inputs().canopy,false);
        if self.options.scripted && let Err(error)=&result {
            self.scripted_product_fault.record_error("standing tree view",error);
        }
        result
    }
    pub(super) fn update_standing_tree_canopy(&mut self,cut:Option<[f32;4]>,canopy:bool,live_edit:bool)->Result<()> {
        let wood_detail = self.graphics_settings.inputs().street.tree_wood as f32;
        self.update_standing_tree_picture(cut,canopy,wood_detail,live_edit)
    }
    /// Same existing producer and paid bank while the manual transaction keeps
    /// the accepted canvas. Do not compare its old Weak<World> picture to newly
    /// replaced pages before rebuilding it; rollback uses accepted inputs too.
    pub(super) fn prepare_manual_standing_picture(&mut self,inputs:sop_app::persistence::graphics::Effective)->Result<bool>{
        self.update_standing_tree_picture(self.standing_tree_cut()?,inputs.canopy,inputs.street.tree_wood as f32,false)?;
        let(Some(gpu),Some(stream))=(&self.gpu,&self.streaming)else{return Ok(false);};
        let ready=gpu.renderer.standing_tree_canopy_ready(inputs.canopy,self.render_detail(),|visit|{
            for r in stream.cache.residents(){if matches!(r.readiness,sop_world::streaming::Readiness::Coarse|sop_world::streaming::Readiness::Fine)&&let Some(p)=&r.payload{visit(&p.world);}}
        })?;
        if ready&&let Err(error)=self.runtime.block_on(gpu.renderer.acknowledge_standing_tree_picture()){
            self.mark_manual_picture_unacknowledged();
            return Err(error);
        }
        Ok(ready)
    }
    fn update_standing_tree_picture(&mut self,cut:Option<[f32;4]>,canopy:bool,wood_detail:f32,live_edit:bool)->Result<()> {
        let detail = self.render_detail();
        let outline=if !detail && self.game.driving && self.game.car.two_wheel().is_none(){
            self.navigation_indicator_pose().zip(self.camera).and_then(|(pose,camera)|{
                let d=self.game.car.dimensions();
                sop_render::standing_trees::CarOutline::from_pose(pose,camera.eye,[d.length,d.width,d.height])
            })
        }else{None};
        let season = sop_core::season::Season::at(self.progress.season_day)
            .context("standing actual season unavailable")?;
        let weather = self.progress.weather.conditions();
        let (Some(camera), Some(gpu), Some(stream)) =
            (self.camera, self.gpu.as_mut(), self.streaming.as_ref())
        else {
            return Ok(());
        };
        if !self.options.stream || !self.options.source_atmosphere {
            return Ok(());
        }
        let input = sop_render::standing_trees::Input {
            outline,
            camera,
            aspect: gpu.config.width.max(1) as f32 / gpu.config.height.max(1) as f32,
            detail,
            wood_detail,
            canopy,
            directional: !self.photo.active() && self.game.view == crate::View::Eye,
            season: [
                season.turn as f32,
                season.blossom as f32,
                season.fresh as f32,
                season.festive as f32,
            ],
            bare: (1. - season.leaf).max(weather.cover) as f32,
            wet: weather.wet as f32,
            snow: weather.cover as f32,
            storm: weather.storm as f32,
            time: self.weather.borrow().time as f32,
            cut,
        };
        let mut worlds=|visit:&mut dyn FnMut(&Arc<sop_world::bounded::World>)| {
            for r in stream.cache.residents() {
                if !matches!(
                    r.readiness,
                    sop_world::streaming::Readiness::Coarse | sop_world::streaming::Readiness::Fine
                ) {
                    continue;
                }
                if let Some(tile) = &r.payload {
                    visit(&tile.world);
                }
            }
        };
        if live_edit{gpu.renderer.check_standing_tree_canopy(canopy,input.detail,&mut worlds)?;}
        gpu.renderer.update_standing_trees(input,worlds)?;
        Ok(())
    }
    pub(super) fn standing_tree_status(&self) -> serde_json::Value {
        #[derive(Clone, Copy, serde::Serialize)]
        struct Sample {
            tile: [i32; 2],
            ordinal: usize,
            root: [f32; 3],
            ground: f32,
            radius: f32,
            kind: usize,
            source_kind:u8,
            down:bool,
            matrix:[f32;16],
            breakable:Option<sop_world::standing_trees::Breakable>,
            distance: f64,
        }
        let mut nearest: [Option<Sample>; 8] = [None; 8];
        if let Some(stream) = &self.streaming {
            for r in stream.cache.residents() {
                let Some(p) = &r.payload else {
                    continue;
                };
                let Some(t) = &p.world.standing else {
                    continue;
                };
                for (i, m) in t.instances.matrices.iter().enumerate() {
                    let distance = (f64::from(m[12]) - self.game.walker.x)
                        .hypot(-f64::from(m[14]) - self.game.walker.y);
                    let kind = if i < t.stats.broadleaf {
                        0
                    } else if i < t.stats.broadleaf + t.stats.big {
                        1
                    } else if i < t.stats.count - t.stats.conifers {
                        2
                    } else {
                        3
                    };
                    let sample = Sample {
                        tile: [r.ticket.tile.0, r.ticket.tile.1],
                        ordinal: i,
                        root: [m[12], m[13], -m[14]],
                        ground: t.ground(i).expect("admitted Source tree pivot") as f32,
                        radius: (m[0] * m[0] + m[1] * m[1] + m[2] * m[2]).sqrt(),
                        kind,
                        source_kind:t.source_kind(i).expect("admitted Source row"),
                        down:t.down(i),
                        matrix:t.matrix(i).expect("admitted Source pose"),
                        breakable:t.breakable(i),
                        distance,
                    };
                    if let Some(at) = nearest
                        .iter()
                        .position(|v| v.is_none_or(|v| distance < v.distance))
                    {
                        for j in (at + 1..8).rev() {
                            nearest[j] = nearest[j - 1];
                        }
                        nearest[at] = Some(sample);
                    }
                }
            }
        }
        let layers=self.streaming.as_ref().map(|s|s.cache.residents().filter_map(|r|r.payload.as_ref().map(|p|serde_json::json!({"ticket":r.ticket,"source_digest":p.source_digest,"preparation":p.world.standing.as_ref().map(|s|s.stats),"error":p.world.standing_error,"native_known_static":p.world.standing.is_some(),"runtime":p.world.standing.as_ref().map(|s|serde_json::json!({"revision":s.revision(),"cache_bytes":s.runtime_bytes()})),"request":p.world.standing_request}))).collect::<Vec<_>>());
        let bytes = self.gpu.as_ref().map(|g| g.renderer.standing_tree_bytes());
        serde_json::json!({"requested":self.options.stream&&self.options.source_atmosphere,"bank_ready":self.gpu.as_ref().is_some_and(|g|g.renderer.standing_tree_status().is_some()),"error":self.gpu.as_ref().and_then(|g|g.standing_error.as_deref()),"view_error":self.standing_view_error,"render":self.gpu.as_ref().and_then(|g|g.renderer.standing_tree_status()),"renderer_bytes":bytes,"model_cpu_bytes":self.standing_source.as_ref().map(|s|s.retained_bytes()),"image_cpu_bytes":self.standing_pixels.as_ref().map(|s|s.retained_bytes()),"wood_cpu_bytes":self.standing_wood.as_ref().map(|s|s.bytes()),"wood_cache_owned":self.standing_wood.as_ref().zip(self.streaming.as_ref()).is_some_and(|(w,s)|w.owned(&s.cache)),"layers":layers,"nearest":nearest,"source_tile_grid":false,"tree_falls":serde_json::json!({"small_broadleaf":self.options.rapier_r2,"shrubs":self.options.rapier_r2,"conifers":self.options.rapier_r2}),"rapier_trunks":self.physics.r2_trunks_active(),"dynamic_tree_shadows":false,"canopy_gpu_allowance_bytes":self.streaming.as_ref().map_or(0,|s|s.standing_gpu_allowance_bytes()),"canopy_edit_ready":self.canopy_edit_available(),"canopy_shadow_policy":"base crowns and street shrub sprays; overhead extra sprays are receivers"})
    }
}
