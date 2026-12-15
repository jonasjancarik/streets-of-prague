//! Only the existing MIRROR_LAYER colour entries, prepared at one sample from
//! the SAME paid immutable AA recipes. No new shader source or asset bank.
pub(super) mod cold;
use crate::{Renderer, antialiasing::Pipeline};
use anyhow::{Context, Result, ensure};
#[derive(Clone)]
pub(crate) struct Colour {
    pub source: wgpu::RenderPipeline,
    pub one: wgpu::RenderPipeline,
}
fn prepare<const N: usize>(device: &wgpu::Device, source: [&Pipeline; N],soft:Option<bool>) -> Result<[Colour; N]> {
    let mut ready: [Option<Colour>; N] = std::array::from_fn(|_| None);
    for (slot, p) in ready.iter_mut().zip(source) {
        *slot = Some(Colour {
            source: p.raw_clone(),
            one: if let Some(soft)=soft{p.prepare_filter(device,1,soft)?}else{p.prepare_samples(device,1)?.context("genuine Source MIRROR colour recipe")?},
        });
    }
    Ok(ready.map(|p| p.expect("every Source capture colour prepared")))
}
fn join_required<const N: usize>(ready:&Option<[Colour;N]>,source:Option<[&Pipeline;N]>)->Result<bool>{
    match (ready,source) {
        (None,None)=>Ok(false),
        (None,Some(_))=>Ok(true),
        (Some(a),Some(b))=>{ensure!(a.iter().zip(b).all(|(a,b)|b.same_raw(&a.source)),"Source probe material colour owner changed");Ok(false)},
        (Some(_),None)=>anyhow::bail!("Source probe MIRROR family owner retired"),
    }
}
fn join<const N:usize>(device:&wgpu::Device,ready:&Option<[Colour;N]>,source:Option<[&Pipeline;N]>)->Result<Option<[Colour;N]>>{
    if join_required(ready,source)? {Ok(Some(prepare(device,source.unwrap(),None)?))} else {Ok(ready.clone())}
}
pub(crate) const CUE_SCRATCH_BYTES:usize=cold::SCRATCH;
// The largest real capture family is the twelve signal colour entries.
pub(crate) const FILTER_SCRATCH_BYTES:usize=std::mem::size_of::<[Option<Colour>;12]>()+crate::antialiasing::probe_scratch_bytes();
#[derive(Clone)]
pub(crate) struct Pipelines {
    pub world: Colour,
    pub stone: Option<[Colour; 1]>,
    pub display: Option<[Colour; 1]>,
    pub windows: Option<[Colour; 3]>,
    pub masonry: Option<[Colour; 1]>,
    pub metals: Option<[Colour; 1]>,
    pub finish: Option<[Colour; 1]>,
    pub paint: Option<[Colour; 1]>,
    pub shops: Option<[Colour; 1]>,
    pub trees: Option<[Colour; 1]>,
    pub lamps: Option<[Colour; 3]>,
    pub trams: Option<[Colour; 3]>,
    pub cranks: Option<[Colour; 1]>,
    pub signals: Option<[Colour; 12]>,
}
impl Pipelines {
    /// Only actual installed MIRROR keys. Recipes come from the same paid
    /// installed-family snapshot; an unknown colour is refused, never omitted.
    pub(crate) fn prepare_owned(&self, recipes: &[Pipeline]) -> Result<Self> {
        // The probe always renders at one sample. Changing primary AA never
        // changes its sample count. Publication still remaps every source key.
        let mut candidate = self.clone();
        let mut complete = true;
        candidate.visit_keys_mut(&mut |old| {
            complete &= recipes.iter().any(|p| p.same_raw(old));
        });
        ensure!(complete, "Source probe colour missing from installed owned recipes");
        Ok(candidate)
    }
    pub(crate) fn prepare_filter(r:&Renderer,soft:Option<bool>)->Result<Self>{
        if soft.is_some() && let Some(probe) = &r.car_probe {
            probe.pipelines.check(r)?;
            return Ok(probe.pipelines.clone());
        }
        let d = &r.device;
        let [world] = prepare(
            d,
            [r.source_scene
                .as_ref()
                .context("Source probe scene")?
                .probe_world_recipe()],soft,
        )?;
        Ok(Self {
            world,
            stone: r
                .native_stone
                .as_ref()
                .map(|p| prepare(d, p.probe_recipes(),soft))
                .transpose()?,
            display: r
                .native_display
                .as_ref()
                .map(|p| prepare(d, p.probe_recipes(),soft))
                .transpose()?,
            windows: r
                .native_windows
                .as_ref()
                .map(|p| prepare(d, p.probe_recipes(),soft))
                .transpose()?,
            masonry: r
                .native_masonry
                .as_ref()
                .map(|p| prepare(d, p.probe_recipes(),soft))
                .transpose()?,
            metals: r
                .native_metals
                .as_ref()
                .map(|p| prepare(d, p.probe_recipes(),soft))
                .transpose()?,
            finish: r
                .native_finish
                .as_ref()
                .map(|p| prepare(d, p.probe_recipes(),soft))
                .transpose()?,
            paint: r
                .native_paint
                .as_ref()
                .map(|p| prepare(d, p.probe_recipes(),soft))
                .transpose()?,
            shops: r
                .native_shop_signs
                .as_ref()
                .map(|p| prepare(d, p.probe_recipes(),soft))
                .transpose()?,
            trees: r
                .standing_trees
                .as_ref()
                .map(|p| prepare(d, p.probe_recipes(),soft))
                .transpose()?,
            lamps: r
                .street_lamps
                .as_ref()
                .map(|p| prepare(d, p.probe_recipes(),soft))
                .transpose()?,
            trams: r
                .tram_service
                .as_ref()
                .map(|p| prepare(d, p.probe_recipes(),soft))
                .transpose()?,
            cranks: r.city_cycles.as_ref().and_then(|p| p.probe_cranks())
                .map(|p| prepare(d, p, soft)).transpose()?,
            signals: r
                .signal_heads
                .as_ref()
                .map(|p| prepare(d, p.probe_recipes(),soft))
                .transpose()?,
        })
    }
    pub fn join_required(&self, r: &Renderer) -> Result<bool> {
        ensure!(
            r.source_scene
                .as_ref()
                .is_some_and(|p| p.probe_world_recipe().same_raw(&self.world.source)),
            "Source probe world colour owner changed"
        );
        let mut changed=false;
        changed |= join_required(
            &self.stone,
            r.native_stone.as_ref().map(|p| p.probe_recipes()),
        )?;
        changed |= join_required(
            &self.display,
            r.native_display.as_ref().map(|p| p.probe_recipes()),
        )?;
        changed |= join_required(
            &self.windows,
            r.native_windows.as_ref().map(|p| p.probe_recipes()),
        )?;
        changed |= join_required(
            &self.masonry,
            r.native_masonry.as_ref().map(|p| p.probe_recipes()),
        )?;
        changed |= join_required(
            &self.metals,
            r.native_metals.as_ref().map(|p| p.probe_recipes()),
        )?;
        changed |= join_required(
            &self.finish,
            r.native_finish.as_ref().map(|p| p.probe_recipes()),
        )?;
        changed |= join_required(
            &self.paint,
            r.native_paint.as_ref().map(|p| p.probe_recipes()),
        )?;
        changed |= join_required(
            &self.shops,
            r.native_shop_signs.as_ref().map(|p| p.probe_recipes()),
        )?;
        changed |= join_required(
            &self.trees,
            r.standing_trees.as_ref().map(|p| p.probe_recipes()),
        )?;
        changed |= join_required(
            &self.lamps,
            r.street_lamps.as_ref().map(|p| p.probe_recipes()),
        )?;
        changed |= join_required(
            &self.trams,
            r.tram_service.as_ref().map(|p| p.probe_recipes()),
        )?;
        changed |= join_required(
            &self.cranks,
            r.city_cycles.as_ref().and_then(|p| p.probe_cranks()),
        )?;
        changed |= join_required(
            &self.signals,
            r.signal_heads.as_ref().map(|p| p.probe_recipes()),
        )?;
        Ok(changed)
    }
    pub fn check(&self,r:&Renderer)->Result<()>{ensure!(!self.join_required(r)?,"Source probe MIRROR family needs paid publication");Ok(())}
    pub fn prepare_join(&self,r:&Renderer)->Result<Self>{
        self.join_required(r)?;
        let d=&r.device;
        Ok(Self{world:self.world.clone(),
            stone:join(d,&self.stone,r.native_stone.as_ref().map(|p|p.probe_recipes()))?,
            display:join(d,&self.display,r.native_display.as_ref().map(|p|p.probe_recipes()))?,
            windows:join(d,&self.windows,r.native_windows.as_ref().map(|p|p.probe_recipes()))?,
            masonry:join(d,&self.masonry,r.native_masonry.as_ref().map(|p|p.probe_recipes()))?,
            metals:join(d,&self.metals,r.native_metals.as_ref().map(|p|p.probe_recipes()))?,
            finish:join(d,&self.finish,r.native_finish.as_ref().map(|p|p.probe_recipes()))?,
            paint:join(d,&self.paint,r.native_paint.as_ref().map(|p|p.probe_recipes()))?,
            shops:join(d,&self.shops,r.native_shop_signs.as_ref().map(|p|p.probe_recipes()))?,
            trees:join(d,&self.trees,r.standing_trees.as_ref().map(|p|p.probe_recipes()))?,
            lamps:join(d,&self.lamps,r.street_lamps.as_ref().map(|p|p.probe_recipes()))?,
            trams:join(d,&self.trams,r.tram_service.as_ref().map(|p|p.probe_recipes()))?,
            cranks:join(d,&self.cranks,r.city_cycles.as_ref().and_then(|p|p.probe_cranks()))?,
            signals:join(d,&self.signals,r.signal_heads.as_ref().map(|p|p.probe_recipes()))?})
    }
    pub fn visit_keys_mut(&mut self, visit: &mut dyn FnMut(&mut wgpu::RenderPipeline)) {
        visit(&mut self.world.source);
        fn rows<const N: usize>(
            a: &mut Option<[Colour; N]>,
            v: &mut dyn FnMut(&mut wgpu::RenderPipeline),
        ) {
            if let Some(a) = a {
                for p in a {
                    v(&mut p.source);
                }
            }
        }
        rows(&mut self.stone, visit);
        rows(&mut self.display, visit);
        rows(&mut self.windows, visit);
        rows(&mut self.masonry, visit);
        rows(&mut self.metals, visit);
        rows(&mut self.finish, visit);
        rows(&mut self.paint, visit);
        rows(&mut self.shops, visit);
        rows(&mut self.trees, visit);
        rows(&mut self.lamps, visit);
        rows(&mut self.trams, visit);
        rows(&mut self.cranks, visit);
        rows(&mut self.signals, visit);
    }
}
