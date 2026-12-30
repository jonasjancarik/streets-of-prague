//! Render-only variation of the existing Source ground producer. Never emits
//! Collector triangles or changes any sampler, cell, level or support owner.
use super::*;
mod seams;
#[cfg(test)]
#[test]
fn longitudinal_profile_is_shared_by_r1_weather_and_picture()->anyhow::Result<()>{
    use crate::{MapIndex,TileMetadata,HeightGrid,bounded::{Tile,TileSurfaces},road_surfaces::Survey};
    let mut index=MapIndex::decode(br#"{"format":2,"area":"fixture","built":"test","size":[40,20],"origin":[20,10],"tile":40,"cols":1,"rows":1,"tiles":[[0,0,0]],"terrain":{"n":5,"step":10}}"#)?;
    let raw=serde_json::to_vec(&serde_json::json!({"area":"fixture","built":"test","version":1,"tiles":["0_0"],"profile":{
        "from":[-10,0],"to":[10,0],"half":2,"shoulder":2,"taper":3,"elevation":[index.reference()+3.,0,0,0],"cross":0.025
    }}))?;
    index.road_trial=Some(std::sync::Arc::new(Survey::read_profile(&raw,&index)?));
    let metadata=TileMetadata::decode(br#"{"i":0,"j":0,"box":[-20,-10,20,10]}"#,&index,0,0)?;
    let grid=HeightGrid{heights:vec![6.;25],n:5,step:10.,labels:None};
    let world=World::streamed_tile_with_surfaces(std::sync::Arc::new(index),Tile{metadata,grid},crate::Mesh::default(),0,0,TileSurfaces::default())?;
    assert_eq!(grade_boxes(&world,32)?.0,[[-10.,-4.,10.,4.]]);
    for (x,y,side,h) in [(0.,0.,None,3.),(0.,1.,Some(0),3.025),(0.,1.,Some(1),6.),(10.,0.,None,6.)]{
        assert!((world.ground_on(x,y,side)-h).abs()<1e-8);
        assert!((world.capture_base_on(x,y,side)-h).abs()<1e-8);
    }
    let weather=world.into_weather_projection()?;
    assert_eq!(weather.weather_terrain([0.,0.],false),Some(3.));
    assert_eq!(weather.weather_terrain([0.,0.],true),Some(6.));
    Ok(())
}
#[cfg(test)]
#[test]
fn surveyed_ground_keeps_order_sides_and_weather_after_source_release() -> anyhow::Result<()> {
    use crate::{MapIndex, TileMetadata, HeightGrid, bounded::{Tile, TileSurfaces}, road_surfaces::{Patch, Prepared}};
    let index = std::sync::Arc::new(MapIndex::decode(br#"{"format":2,"area":"fixture","built":"test","size":[40,20],"origin":[20,10],"tile":40,"cols":1,"rows":1,"tiles":[[0,0,0]],"terrain":{"n":5,"step":10}}"#)?);
    let reference = index.reference();
    let survey = {
        let patch = |id: &str, h: f64, lower: bool| Patch {
            id: id.into(), r#box: [-2.,-2.,2.,2.], n: [5,5],
            weights: (0..25).map(|i| if i%5>0 && i%5<4 && (5..20).contains(&i) {255} else {0}).collect(),
            heights: Some(vec![reference + h; 25]), lower_only: lower.then_some(true), z: None,
        };
        let rows = [patch("lower", 3., true), patch("next", 2., false)];
        let fits = Prepared::new(&rows, reference)?;
        let owned = fits.to_tile_owned(4096)?;
        assert!(fits.to_tile_owned(owned.owned_bytes()-1).is_err());
        owned
    };
    let metadata = TileMetadata::decode(br#"{"i":0,"j":0,"box":[-20,-10,20,10],"terraces":[{"label":2,"polys":[[[[0.5,-1],[1.5,-1],[1.5,1],[0.5,1]]]]}]}"#, &index,0,0)?;
    let grid = HeightGrid { heights: vec![6.;25], n: 5, step: 10., labels: None };
    let world = World::streamed_tile_with_surfaces(index, Tile {metadata, grid},
        crate::Mesh::default(), 0, 0, TileSurfaces {survey:Some(survey), ..Default::default()})?;
    assert!(grade_boxes(&world, 63).is_err());
    assert_eq!(grade_boxes(&world, 64)?.0, [[-2.,-2.,2.,2.];2]);
    for (x, side, expected) in [(0.,None,2.), (0.,Some(1),6.), (1.,None,6.), (1.,Some(0),2.), (2.,None,6.)] {
        assert_eq!(world.ground_on(x,0.,side),expected);
        assert_eq!(world.capture_base_on(x,0.,side),expected);
    }
    let weather = world.into_weather_projection()?;
    assert_eq!(weather.weather_terrain([0.,0.], false), Some(2.));
    assert_eq!(weather.weather_terrain([0.,0.], true), Some(6.));
    assert_eq!(weather.weather_terrain([1.,0.], false), Some(6.));
    Ok(())
}
pub(super) use seams::Street;
use crate::{ground_subdivision as g, ground_quality::Spacing, road_height::Side};
// The final argument is the actual live kernel/cache capacity at emission,
// prepaid beside display old/new growth and the render witness lookup/growth.
type Emit<'a>=dyn FnMut([[f64;3];3],Option<[f64;3]>,usize)->Result<()>+'a;
#[derive(Clone, Copy)]
pub(in super::super) enum GroundPicture { None { bytes:usize }, Default { bytes:usize }, Quality { spacing:Spacing, bytes:usize } }
#[cfg(all(test,not(target_arch="wasm32")))]
#[test]
fn dense_ground_kernel_pays_live_mesh_and_witness_before_emission() {
    use crate::ground_work::Profile::{NativeFullCityCache49, Shared};
    let mib=1024*1024;
    let phase=GroundPicture::Quality {spacing:Spacing{fine:4.,flat:8.},bytes:30*mib};
    let kernel=phase.kernel_budget(NativeFullCityCache49,6*mib,9*mib).unwrap();
    assert_eq!(kernel.bytes(),15*mib);
    assert!(phase.kernel_budget(NativeFullCityCache49,6*mib,24*mib+1).is_err());
    assert!(phase.kernel_budget(NativeFullCityCache49,usize::MAX,1).is_err());
    assert!(phase.kernel_budget(Shared,0,0).is_err());
}

#[cfg(all(test,not(target_arch="wasm32")))]
#[test]
fn refined_components_share_the_prepaid_worker_tail() {
    use crate::ground_work::Profile::{NativeFullCityCache49 as Native, Shared};
    let mib = 1024 * 1024;
    let phase = GroundPicture::Quality { spacing: Spacing::default(), bytes: 96 * mib };
    let charged = phase.remaining(44 * mib).unwrap();
    assert_eq!(charged.component(Native, 44 * mib).unwrap().bytes(), 52 * mib);
    assert_eq!(phase.component(Native, 0).unwrap().bytes(), RENDER_APPEND_BYTES);
    assert_eq!(phase.component(Shared, 0).unwrap().bytes(), 96 * mib);
    let joined = GroundPicture::Default { bytes: charged.bytes() };
    assert_eq!(joined.component(Native, 44 * mib).unwrap().bytes(), 20 * mib);
    assert!(charged.remaining(52 * mib + 1).is_err());
}
#[cfg(all(test,not(target_arch="wasm32")))]
#[test]
fn native_growth_uses_remaining_bytes_without_weakening_shared() {
    use crate::ground_work::Profile::{NativeFullCityCache49 as Native,Shared};
    let triangle=[[0.,0.,0.],[1.,0.,0.],[0.,1.,0.]];
    let mut witness=crate::physics_source::render_ground::Builder::new(0,Provenance::TerrainTin,false);
    let mut mesh=Mesh::default();
    let kernel=1234;
    let bytes=crate::pavement_laying::mesh_bytes(&mesh)+3*std::mem::size_of::<crate::Vertex>();
    let phase=GroundPicture::Default{bytes};
    let mut emit=|profile,limit|phase.render_witness(profile,&mut mesh,triangle,[1.;3],true,Kind::Terrain,&mut witness,limit,kernel,None);
    assert!(emit(Shared,kernel+bytes).is_err());
    assert!(emit(Native,kernel+bytes-1).is_err());
    emit(Native,kernel+bytes).unwrap();
    assert_eq!(mesh.vertices.len(),3);
    assert_eq!(mesh.vertices.capacity(),3);
}

impl GroundPicture {
    // Paid siblings have already been deducted from the worker phase. The
    // kernel coexists with the live mesh, not a second full display family.
    // render_witness checks each actual old + new buffer and witness growth
    // against this same phase including retained kernel bytes before allocation.
    pub(super) fn kernel_budget(self,profile:crate::ground_work::Profile,witness:usize,mesh:usize)->Result<Self>{
        if !matches!(self,Self::Quality{..}) { return Ok(self); }
        let display=if profile==crate::ground_work::Profile::Shared {32*1024*1024} else {mesh};
        self.remaining(crate::streaming::checked_bytes([witness,display])?)
    }
    pub(super) fn bytes(self)->usize {match self{Self::None{bytes}|Self::Default{bytes}|Self::Quality{bytes,..}=>bytes}}
    #[allow(clippy::too_many_arguments)]
    pub(super) fn render_witness(self,profile:crate::ground_work::Profile,mesh:&mut Mesh,t:[[f64;3];3],color:[f32;3],up:bool,kind:Kind,witness:&mut crate::physics_source::render_ground::Builder,phase:usize,kernel:usize,cancel:Option<&dyn Fn()->bool>)->Result<()>{
        if matches!(self,Self::None{..}){return Ok(());}
        let stride=std::mem::size_of::<crate::Vertex>();
        let target=16*1024*1024/stride;
        let needed=mesh.vertices.len().checked_add(3).context("ground corner overflow")?;
        let old=mesh.vertices.capacity();
        let shared=profile==crate::ground_work::Profile::Shared;
        // The display array is moved, not appended. Native still pays the
        // old array during growth and the completed mesh stays below 64 MiB.
        let cap=if shared {target} else {RENDER_APPEND_BYTES/stride};
        ensure!(needed<=cap,"R1 render output budget {kind:?} {needed}/{cap}");
        let preferred=if old>=needed{0}else if needed<=target{(old.max(64)*2).min(target).max(needed)}else{(old+4*1024*1024/stride).min(cap).max(needed)};
        let held=crate::pavement_laying::mesh_bytes(mesh);
        // Keep Shared's original growth request. Native reserves the required
        // triangle first so optional spare capacity cannot crowd out witness
        // growth. The witness checks both old and new storage during its resize.
        let minimum=if shared || preferred==0 {preferred} else {needed};
        let output=crate::streaming::checked_bytes([held,minimum*stride])?;
        ensure!(output<=self.bytes(),"ground render old+growth phase limit {kind:?}: need={needed} held={held} output={output} limit={} phase={phase} kernel={kernel}", self.bytes());
        let raw=crate::streaming::checked_bytes([kernel,output])?;
        let available=phase.checked_sub(raw).context("render ground witness actual callback overlap")?;
        witness.triangle(kind,t,available,cancel)?;
        ensure!(witness.bytes()<=available,"render ground witness callback phase {kind:?}: need={needed} witness={} available={available} phase={phase} kernel={kernel} output={output}", witness.bytes());
        let next=if preferred==minimum {preferred} else {
            let free=(phase-kernel-witness.bytes()).min(self.bytes())-held;
            preferred.min(free/stride)
        };
        if next!=0{
            let mut v=Vec::new();
            v.try_reserve_exact(next)?;
            ensure!(v.capacity()<=next,"R1 render allocation capacity");
            v.append(&mut mesh.vertices);
            mesh.vertices=v;
        }
        mesh.triangle(t.map(|p|point([p[0],p[1]],p[2])),color);
        if up{for v in mesh.vertices.iter_mut().rev().take(3){v.normal=[0.,1.,0.];}}
        Ok(())
    }
    // The caller has already deducted every complete sibling from the
    // worker phase. Native refined layers are moved to separate owners.
    // Charge old + new storage of the current component against both the
    // remaining phase and its append limit. The legacy mesh stays together.
    pub(super) fn component(self, profile: crate::ground_work::Profile, siblings: usize) -> Result<Self> {
        if profile == crate::ground_work::Profile::Shared {
            return Ok(self);
        }
        let limit = if matches!(self, Self::Quality { .. }) {
            RENDER_APPEND_BYTES
        } else {
            RENDER_APPEND_BYTES.checked_sub(siblings).context("ground display siblings")?
        };
        Ok(self.capped(limit))
    }
    pub(super) fn capped(self,cap:usize)->Self{match self{Self::None{bytes}=>Self::None{bytes:bytes.min(cap)},Self::Default{bytes}=>Self::Default{bytes:bytes.min(cap)},Self::Quality{spacing,bytes}=>Self::Quality{spacing,bytes:bytes.min(cap)}}}

    pub(super) fn remaining(self,held:usize)->Result<Self>{match self{Self::Quality{spacing,bytes}=>Ok(Self::Quality{spacing,bytes:bytes.checked_sub(held).context("ground render actual phase overlap")?}),Self::Default{bytes}=>Ok(Self::Default{bytes:bytes.checked_sub(held).context("ground default actual phase overlap")?}),Self::None{bytes}=>Ok(Self::None{bytes:bytes.checked_sub(held).context("ground physical actual phase overlap")?})}}
    #[allow(clippy::too_many_arguments)]
    pub(super) fn surface(self,world:&World,p:[[f64;2];3],lift:f64,cut:&mut Option<crate::terrain_cut::Index>,_cancel:Option<&dyn Fn()->bool>,_limit:u64,_work:&mut u64,emit:&mut dyn FnMut([[f64;3];3])->Result<()>)->Result<()>{
        if let Self::Quality{bytes,..}=self{
            let remaining=_limit.checked_sub(*_work).context("ground coarse seed remaining work")?;
            let n=seed(world,p,bytes,remaining,_cancel,emit)?;*_work=_work.checked_add(n).context("ground coarse seed work")?;return Ok(());
        }
        world.surface_source(p,lift,cut,emit)

    }
    #[allow(clippy::too_many_arguments)]
    pub(super) fn finish(self,world:&World,gaps:Option<&kerbs::Prepared>,input:&[[[f64;3];3]],cache:&mut Option<Vec<[f64;4]>>,cancel:Option<&dyn Fn()->bool>,limit:u64,work:&mut u64,emit:&mut dyn FnMut([[f64;3];3],usize)->Result<()>)->Result<()>{
        self.finish_attributed(world,input,cache,None,None,None,gaps,cancel,limit,work,&mut|t,_,held|emit(t,held))
    }
    #[allow(clippy::too_many_arguments)]
    pub(super) fn finish_with_extra(self,world:&World,input:&[[[f64;3];3]],cache:&mut Option<Vec<[f64;4]>>,extra:&dyn Fn(usize,[f64;3])->Result<f64>,cancel:Option<&dyn Fn()->bool>,limit:u64,work:&mut u64,emit:&mut dyn FnMut([[f64;3];3],[f64;3],usize)->Result<()>)->Result<()>{
        self.finish_attributed(world,input,cache,Some(extra),None,None,None,cancel,limit,work,&mut|t,uv,held|emit(t,uv.context("actual Source scalar absent")?,held))
    }
    #[allow(clippy::too_many_arguments)]
    pub(super) fn finish_attributed(self,world:&World,input:&[[[f64;3];3]],cache:&mut Option<Vec<[f64;4]>>,extra:Option<&dyn Fn(usize,[f64;3])->Result<f64>>,street:Option<(&mut Street,bool)>,base:Option<&mut crate::terrain_cut::BaseCuts>,gaps:Option<&kerbs::Prepared>,cancel:Option<&dyn Fn()->bool>,limit:u64,work:&mut u64,emit:&mut Emit<'_>)->Result<()>{
        let Self::Quality{spacing,bytes}=self else{return Ok(());};
        if input.is_empty(){return Ok(());}
        let remaining=limit.checked_sub(*work).context("ground render remaining work")?;
        let n=finish(world,input,spacing,bytes,remaining,cache,extra,street,base,gaps,cancel,emit)?;
        *work=work.checked_add(n).context("ground render work overflow")?;Ok(())
    }

}
struct Source<'a> { world:&'a World, gaps:Option<&'a kerbs::Prepared>, sides:Option<crate::steps::Sides<'a>>, cancel:Option<&'a dyn Fn()->bool> }
impl Source<'_>{fn h(&self,x:f64,y:f64,side:Side)->Result<f64>{ensure!(!self.cancel.is_some_and(|f|f()),"ground render cancelled");let h=self.world.tram_ground(x,y,match side{Side::Label(n)=>Some(n),_=>None});ensure!(h.is_finite(),"ground render authenticated height absent");Ok(h)}}
impl g::BendSource for Source<'_>{type Error=anyhow::Error;fn side(&mut self,x:f64,y:f64)->Result<u8>{Ok(self.sides.as_ref().map_or(0,|s|s.at(x,y)))}fn heights(&mut self,x:f64,y:f64,s:Side)->Result<[f64;3]>{let v=[self.h(x,y,s)?,self.world.tram_depth(x,y,true),self.world.tram_depth(x,y,false)];ensure!(v.iter().all(|v|v.is_finite()),"ground render authenticated kerb absent");Ok(v)}}
impl g::RefinementSource for Source<'_>{
    fn crosses_track_edge(&self,a:[f64;2],b:[f64;2])->bool{self.gaps.is_some_and(|k|k.crosses_track_edge(a,b))}
    fn terrain_detail(&self,x:f64,y:f64)->Option<(bool,bool,u8)>{self.world.terrain_detail(x,y)}
    fn height(&mut self,x:f64,y:f64,s:Option<Side>)->Result<f64>{self.h(x,y,s.unwrap_or(Side::False))}}
impl g::CutSource for Source<'_>{type Error=anyhow::Error;fn label(&mut self,x:f64,y:f64)->Result<u8>{g::BendSource::side(self,x,y)}}
fn kernel<T,E:std::fmt::Debug>(r:std::result::Result<T,g::Error<E>>)->Result<T>{r.map_err(|e|anyhow::anyhow!("ground render Source finish: {e:?}"))}
// Exact Source magistrala.ts gradeBoxes insertion order/union; not road polygons.
pub(crate) fn grade_boxes(world:&World,available:usize)->Result<(Vec<[f64;4]>,u64)>{
    collect_boxes(world,available,true)
}
pub(crate) fn depth_boxes(world:&World,available:usize)->Result<(Vec<[f64;4]>,u64)>{
    collect_boxes(world,available,false)
}
fn collect_boxes(world:&World,available:usize,include_walk_and_profile:bool)->Result<(Vec<[f64;4]>,u64)>{
    let rows=&world.tiles[0].metadata.magistrala;ensure!(rows.len()<=65_536,"ground grade count");
    let surveys = world.survey.as_ref().map_or(0, crate::road_surfaces::Prepared::count);
    let extra=usize::from(world.underpass.is_some())+surveys+usize::from(world.road_profile.is_some());
    let bound=rows.len().checked_mul(std::mem::size_of::<(i64,[f64;4])>()+32).and_then(|n|n.checked_add(extra*32)).context("ground grade allocation bound")?;
    ensure!(bound<=available,"ground grade actual phase");let mut grouped=Vec::<(i64,[f64;4])>::new();grouped.try_reserve_exact(rows.len())?;let mut work=0u64;
    for p in rows.iter().filter(|p|p[0]==0.){
        let pad=p[1]+3.;let b=[p[2].min(p[6])-pad,p[3].min(p[7])-pad,p[2].max(p[6])+pad,p[3].max(p[7])+pad];
        let key=((b[0]+b[2])/96.).floor() as i64*65536+((b[1]+b[3])/96.).floor() as i64;
        let mut found=false;for (k,old) in &mut grouped{work+=1;ensure!(work<=SOURCE_GROUND_WORK,"ground grade work limit");if *k==key{*old=[old[0].min(b[0]),old[1].min(b[1]),old[2].max(b[2]),old[3].max(b[3])];found=true;break;}}
        if !found{grouped.push((key,b));}
    }
    let mut out=Vec::new();out.try_reserve_exact(grouped.len()+extra)?;
    if let Some(fits) = &world.survey {
        out.extend(fits.boxes());
        work += surveys as u64;
        ensure!(work <= SOURCE_GROUND_WORK, "ground survey work limit");
    }
    out.extend(grouped.into_iter().map(|(_,b)|b));
    if include_walk_and_profile && let Some(fit)=&world.underpass{out.push(fit.bounds());}
    // ground.ts only falls back to the profile bounds if no boxes were supplied.
    if include_walk_and_profile && out.is_empty() && let Some(profile)=&world.road_profile{out.push(profile.bounds());}
    Ok((out,work))
}
// Source's existing default flat8 partition is only a local mask traversal
// seed, never a floor/physical/render publication. Actual requested2/4 finish
// still runs afterwards using the genuine page height/grade/step provider.
fn seed(world:&World,mut p:[[f64;2];3],available:usize,work_budget:u64,cancel:Option<&dyn Fn()->bool>,emit:&mut dyn FnMut([[f64;3];3])->Result<()>)->Result<u64>{
    ensure!(!cancel.is_some_and(|f|f()),"ground coarse seed cancelled");
    ensure!(available>=std::mem::size_of::<g::Geometry>()+3*(24+std::mem::size_of::<usize>()),"ground coarse seed input phase");
    if cross(p[0],p[1],p[2])<0.{p.swap(1,2);}
    let mut geometry=g::Geometry::default();geometry.positions.try_reserve_exact(3)?;geometry.indices.try_reserve_exact(3)?;
    geometry.positions.extend(p.map(|[x,y]|[x,0.,-y]));geometry.indices.extend([0,1,2]);
    let mut source=Source{world,sides:None,gaps:None,cancel};let coarse=Spacing::default().flat;
    let limits=g::Limits{vertices:131_072,indices:786_432,bytes:available.min(g::Limits::default().bytes),work:work_budget.min(g::Limits::default().work)};
    let prepared=kernel(g::prepare_refined(geometry,g::RefinementSettings{bend:g::BendSettings{fine:coarse,flat:coarse,road_boxes:None,has_sides:false},afloat:false,raster:None},&mut source,limits))?;
    let work=prepared.work.checked_add(prepared.geometry.indices.len() as u64).context("ground coarse seed emitted work")?;ensure!(work<=work_budget,"ground coarse seed aggregate work");
    let g=prepared.geometry;for ids in g.indices.as_chunks::<3>().0{ensure!(!cancel.is_some_and(|f|f()),"ground coarse seed cancelled");emit(ids.map(|i|{let p=g.positions[i];[p[0],-p[2],0.]}))?;}Ok(work)
}
#[allow(clippy::too_many_arguments)]
fn finish(world:&World,input:&[[[f64;3];3]],spacing:Spacing,available:usize,work_budget:u64,cache:&mut Option<Vec<[f64;4]>>,extra:Option<&dyn Fn(usize,[f64;3])->Result<f64>>,street:Option<(&mut Street,bool)>,base:Option<&mut crate::terrain_cut::BaseCuts>,gaps:Option<&kerbs::Prepared>,cancel:Option<&dyn Fn()->bool>,emit:&mut Emit<'_>)->Result<u64>{
    spacing.validate()?;ensure!(!cancel.is_some_and(|f|f()),"ground render cancelled");
    // Existing shared kernel's128MiB ceiling remains unchanged. This child is
    // additionally capped by the real remaining prepaid Source worker tail.
    let available=available.min(g::Limits::default().bytes);let tile=&world.tiles[0].metadata;
    let grade_work=if cache.is_none(){let (boxes,work)=grade_boxes(world,available)?;*cache=Some(boxes);work}else{0};
    let boxes=cache.as_ref().context("ground page grade context absent")?;
    let mut source=Source{world,gaps,sides:crate::steps::Sides::new(world.water_has_labels().then(||tile.terraces.as_deref().unwrap_or(&[])),tile.areas.get("water").map_or(&[],Vec::as_slice)),cancel};
    let outlines=source.sides.as_ref().map_or(0,|s|s.outlines().count());
    let outline_bytes=source.sides.as_ref().map_or(0,|s|s.outlines().map(|(_,p)|std::mem::size_of::<Polygon>()+p.len()*std::mem::size_of::<Vec<[f64;2]>>()+p.iter().map(|r|r.len()*16).sum::<usize>()).sum());
    let held=std::mem::size_of::<Source<'_>>()+boxes.capacity()*32+outline_bytes+outlines*std::mem::size_of::<Polygon>();
    ensure!(held+512<=available,"ground render step input phase");
    let mut limits=g::Limits{vertices:131_072,indices:786_432,bytes:available-held,work:work_budget.checked_sub(grade_work).context("ground grade remaining work")?.min(g::Limits::default().work)};
    let corners=input.len().checked_mul(3).context("ground seed corners")?;
    ensure!(corners<=limits.indices,"ground Source batch seed index count; tile=({},{}),corners={corners},index_limit={}",tile.i,tile.j,limits.indices);
    // Raw deindexed corners are indices, not unique vertices. The exact
    // lookup already preserves first-appearance order and scalar seams. Fund
    // its actual bounded unique capacity and refuse BEFORE a new unique row
    // could exceed the unchanged kernel vertex ceiling.
    let vertices=corners.min(limits.vertices);
    let index_bytes=crate::physics_source::vertex_index::Index::bytes(vertices)?;
    let seed_bytes=crate::streaming::checked_bytes([vertices.checked_mul(24+if extra.is_some(){8}else{0}).context("ground unique seed bytes")?,corners.checked_mul(std::mem::size_of::<usize>()).context("ground seed index bytes")?,index_bytes,std::mem::size_of::<g::Geometry>(),std::mem::size_of::<crate::physics_source::vertex_index::Index>()])?;
    ensure!(seed_bytes<=limits.bytes,"ground indexed Source batch seed phase");
    let mut index_work=(index_bytes/8) as u64;ensure!(index_work<=limits.work,"ground Source index initialization work");
    let mut index=crate::physics_source::vertex_index::Index::new(vertices)?;
    let mut geometry=g::Geometry::default();geometry.positions.try_reserve_exact(vertices)?;geometry.indices.try_reserve_exact(corners)?;
    ensure!(geometry.positions.capacity()<=vertices&&geometry.indices.capacity()<=corners,"ground indexed seed actual allocation capacity");
    if extra.is_some(){let mut values=Vec::new();values.try_reserve_exact(vertices)?;ensure!(values.capacity()<=vertices,"ground scalar seed actual capacity");geometry.extra=Some(values);}
    for (ordinal,t) in input.iter().enumerate(){ensure!(!cancel.is_some_and(|f|f()),"ground Source seed indexing cancelled");let mut p=t.map(|p|[p[0],p[1]]);if cross(p[0],p[1],p[2])<0.{p.swap(1,2);}
        for [x,y] in p{let point=[x,0.,-y];let value=extra.map(|f|f(ordinal,[x,y,0.])).transpose()?;
            // Every seed is flattened to y=+0. The optional genuine scalar
            // occupies that otherwise fixed key word, preserving exact UV
            // seams without merging unequal attributes or changing positions.
            let mut bits=point.map(f64::to_bits);if let Some(value)=value{bits[1]=value.to_bits();}
            let remaining=usize::try_from(limits.work.checked_sub(index_work).context("ground Source index remaining work")?)?;
            let(slot,old,probes)=index.find_by(0,bits,|_,i|{let mut b=geometry.positions[i].map(f64::to_bits);if let Some(values)=&geometry.extra{b[1]=values[i].to_bits();}b},remaining)?;
            index_work=index_work.checked_add(probes as u64+1+if value.is_some(){32}else{0}).context("ground Source index work")?;ensure!(index_work<=limits.work,"ground Source index work limit");
            let id=if let Some(id)=old{usize::try_from(id)?}else{let id=geometry.positions.len();ensure!(id<limits.vertices,"ground Source batch unique vertex count; tile=({},{}),corners={corners},unique_next={},vertex_limit={},index_limit={}",tile.i,tile.j,id+1,limits.vertices,limits.indices);geometry.positions.push(point);if let(Some(value),Some(values))=(value,&mut geometry.extra){values.push(value);}index.insert(slot,0,u32::try_from(id)?);id};geometry.indices.push(id);
        }
    }
    drop(index); // The actual temporary table is gone before kernel allocation.
    limits.work=limits.work.checked_sub(index_work).context("ground indexed kernel remaining work")?;
    // Source tileWorker ignores fine on a lattice; only a genuine TIN reads it.
    let fine=spacing.fine_for_tin(world.relief_has_tin());
    #[cfg(test)] let seed_count=geometry.positions.len();
    let refined=kernel(g::prepare_refined_render(geometry,g::RefinementSettings{bend:g::BendSettings{fine,flat:spacing.flat,road_boxes:(!boxes.is_empty()).then_some(boxes.as_slice()),has_sides:source.sides.is_some()},afloat:false,raster:None},&mut source,limits)).context("Source ground render refinement")?;
    #[cfg(test)] let refinement_work=refined.work;
    let (refined,sides)=if let Some(s)=&source.sides {let copied=s.outlines().map(|(_,p)|p.clone()).collect();let cut=kernel(g::prepare_cut(refined,copied,&mut source,limits)).context("Source ground step arrangement")?;(cut.prepared,Some(cut.sides))}else{(refined,None)};
    if let (Some(base),Some(labels))=(base,sides.as_ref()){
        let n=labels.iter().filter(|&&s|s!=0).count();
        ensure!(n<=131_072,"labelled base exceeds admitted terrain vertices");
        base.reserve(n)?;
        for (p,&side) in refined.geometry.positions.iter().zip(labels){
            if side!=0 {base.add([p[0],-p[2]])?;}
        }
    }
    #[cfg(test)] let cut_work=refined.work;
    let mut conformed=kernel(g::conform(refined,sides,tile.r#box,2.,limits)).context("Source ground tile-edge conform")?;
    // Same height-present tail as pack_draped, retaining f64 until the existing
    // renderer handoff. No display Mesh can enter the physical collector.
    for (i,p) in conformed.prepared.geometry.positions.iter_mut().enumerate(){let side=conformed.sides.as_ref().map_or(Side::False,|s|Side::Label(s[i]));p[1]=source.h(p[0],-p[2],side)?;}
    let work=conformed.prepared.work.checked_add(grade_work).and_then(|n|n.checked_add(index_work)).and_then(|n|n.checked_add((conformed.prepared.geometry.positions.len()*2+conformed.prepared.geometry.indices.len()) as u64)).context("ground render aggregate work")?;ensure!(work<=work_budget,"ground render aggregate work limit");
    #[cfg(test)] eprintln!("ground finish actual tile=({},{}),fine={},input={},seed_vertices={},vertices={},indices={},work={},grade={},index={},refine={},cut={},conform={},tail={}",tile.i,tile.j,spacing.fine,input.len(),seed_count,conformed.prepared.geometry.positions.len(),conformed.prepared.geometry.indices.len(),work,grade_work,index_work,refinement_work,cut_work-refinement_work,conformed.prepared.work-cut_work,conformed.prepared.geometry.positions.len()*2+conformed.prepared.geometry.indices.len());
    let emission_held=crate::streaming::checked_bytes([held,conformed.prepared.geometry.retained_bytes(),conformed.sides.as_ref().map_or(0,Vec::capacity)])?;
    let g=conformed.prepared.geometry;
    if g.extra.is_none(){
        let scratch=available.checked_sub(emission_held).context("ground seam emission overlap")?;
        if let Some((batch,sett))=street{
            let total=work.checked_add((g.indices.len()+g.positions.len()) as u64).context("street batch work")?;
            ensure!(total<=work_budget,"street batch work limit");
            batch.append(sett,&g,conformed.sides.as_deref(),scratch)?;
            return Ok(total)
        }
        let used=seams::emit(&g,conformed.sides.as_deref(),scratch,work_budget-work,cancel,|_,t,bytes|{
            emit(t.map(|i|{let p=g.positions[i];[p[0],-p[2],p[1]]}),None,emission_held+bytes)
        })?;
        return Ok(work+used)
    }
    for t in g.indices.as_chunks::<3>().0{ensure!(!cancel.is_some_and(|f|f()),"ground render cancelled");emit(t.map(|i|{let p=g.positions[i];[p[0],-p[2],p[1]]}),g.extra.as_ref().map(|extra|t.map(|i|extra[i])),emission_held)?;}Ok(work)
}

/// Exact immutable Source footprint AABBs. Existing inclusive rejection,
/// triangulation, holes and contributor order remain in coverage_prepared.
pub(super) struct Bounds{pub polys:Vec<[f64;4]>,pub extra:Vec<[f64;4]>,pub work:u64}
impl Bounds{
    pub const GROUP: usize = 16;
    // Use spare entries in the existing paid allocation only. A full
    // footprint roster keeps the original ungrouped scan.
    pub fn groups(polys: usize, extra: usize) -> usize {
        let n = extra.div_ceil(Self::GROUP);
        if extra > Self::GROUP && polys + extra + n <= 8192 { n } else { 0 }
    }
    pub const MAX_BYTES:usize=8192*32+std::mem::size_of::<Self>();
    pub fn bytes(polys:usize,extra:usize,profile:crate::ground_work::Profile)->Result<usize>{
        let count=polys.checked_add(extra).context("Source immutable bounds count overflow")?;
        // Keep the SAME8192-entry prepaid byte envelope. Native can distribute
        // it across the independently bounded stair and kerb streams; Shared
        // keeps its previous individual4096 ceiling as well.
        ensure!(polys<=4096&&count<=8192&&(extra<=4096||profile!=crate::ground_work::Profile::Shared),"Source immutable bounds count");
        (count+Self::groups(polys,extra)).checked_mul(32).and_then(|n|n.checked_add(std::mem::size_of::<Self>())).context("Source immutable bounds bytes")
    }
    pub fn retained_bytes(&self)->usize{std::mem::size_of::<Self>()+(self.polys.capacity()+self.extra.capacity())*32}
    pub fn prepare<'a>(polys:impl ExactSizeIterator<Item=&'a Polygon>,extra:&[[[f64;3];3]],budget:u64,cancel:Option<&dyn Fn()->bool>,profile:crate::ground_work::Profile)->Result<Self>{
        let count=polys.len();let bytes=Self::bytes(count,extra.len(),profile)?;
        let mut out=Self{polys:Vec::new(),extra:Vec::new(),work:0};out.polys.try_reserve_exact(count)?;let groups=Self::groups(count,extra.len());out.extra.try_reserve_exact(extra.len()+groups)?;ensure!(out.retained_bytes()<=bytes,"Source immutable bounds allocation capacity");
        let mut scan=|points:&mut dyn Iterator<Item=[f64;2]>|->Result<[f64;4]>{let mut b=[f64::INFINITY,f64::INFINITY,f64::NEG_INFINITY,f64::NEG_INFINITY];for p in points{ensure!(!cancel.is_some_and(|f|f()),"Source immutable bounds cancelled");out.work=out.work.checked_add(8).context("Source immutable bounds work")?;ensure!(out.work<=budget,"Source immutable bounds preparation limit");ensure!(p.iter().all(|v|v.is_finite()),"R1 coverage coordinate");b=[b[0].min(p[0]),b[1].min(p[1]),b[2].max(p[0]),b[3].max(p[1])];}Ok(b)};
        for p in polys{out.polys.push(scan(&mut p.iter().flatten().copied())?);}
        for t in extra{out.extra.push(scan(&mut t.iter().map(|p|[p[0],p[1]]))?);}
        for i in 0..groups {
            ensure!(!cancel.is_some_and(|f| f()), "Source group bounds cancelled");
            let start = i * Self::GROUP;
            let end = (start + Self::GROUP).min(extra.len());
            out.work = out.work.checked_add(8 * (end - start) as u64).context("Source group bounds work")?;
            ensure!(out.work <= budget, "Source group bounds preparation limit");
            let mut a = out.extra[start];
            for v in &out.extra[start + 1..end] {
                a = [a[0].min(v[0]), a[1].min(v[1]), a[2].max(v[2]), a[3].max(v[3])];
            }
            out.extra.push(a);
        }
        Ok(out)
    }
}

#[cfg(test)]
mod upper_bounds_tests{
    use super::*;
    #[test]
    fn native_upper_redistributes_only_the_existing_prepaid_bounds_entries(){
        use crate::ground_work::Profile;
        assert!(Bounds::bytes(1,4097,Profile::Shared).is_err());
        #[cfg(not(target_arch="wasm32"))]{
            assert_eq!(Bounds::bytes(4096,4096,Profile::Shared).unwrap(),Bounds::MAX_BYTES);
            assert_eq!(Bounds::bytes(0,8192,Profile::NativeFullCityCache49).unwrap(),Bounds::MAX_BYTES);
            assert!(Bounds::bytes(1,8192,Profile::NativeFullCityCache49).is_err());
            assert!(Bounds::bytes(0,8193,Profile::NativeFullCityCache49).is_err());
        }
    }
}

mod raised;
pub(super) use raised::{Face, prepare_stones};
