//! Immutable actual Police model ownership shared by same-map City candidates.
use super::*;
use crate::browser::FetchAssets;
use std::sync::Weak;
pub(crate) struct Assets{
    pub models:Arc<crate::native_police_assets::Assets>,
    pub tracks:sop_world::police_tracks::PreparedTracks,
    map:Weak<MapIndex>,
    _renderer:TemporaryCpu,
    _credit:TemporaryCpu,
    _tracks:TemporaryCpu,
}
impl Assets{
    pub async fn prepare(cache:&Cache<PreparedTile>,index:&Arc<MapIndex>,source:&FetchAssets,map_base:&str)->Result<Arc<Self>>{
        let wrapper=size_of::<Self>()+4*size_of::<usize>();
        let mut credit=cache.reserve_temporary_cpu(crate::native_police_assets::Assets::staging_bound().checked_add(wrapper).context("Police cold ownership invoice")?).context("Police actual bounded asset preparation")?;
        let models=crate::native_police_assets::Assets::prepare_with_read(&async |path:&str,remaining:usize|{
            let raw=source.read_limited(path,None,remaining,false).await?.context("required actual Police asset")?;
            source_input(path,&raw)?;Ok(raw)
        }).await?;
        let actual=models.retained_bytes().checked_add(wrapper).context("Police retained asset invoice")?;
        ensure!(actual<=credit.bytes(),"Police actual decoded model ownership");credit.shrink_to(actual)?;
        let mut renderer_bytes=sop_render::police_cars::cpu_preparation_bytes(&models.bodies);
        for role in models.roles(){renderer_bytes=renderer_bytes.checked_add(sop_render::city_avatars::source_police_people_cpu_capacity_bytes(role,1024)?).context("Police role coordinator invoice")?;}
        renderer_bytes=renderer_bytes.checked_add(sop_render::police_air::coordinator_bytes(&models.air,1)?).context("Police air coordinator invoice")?;
        let renderer=cache.reserve_temporary_cpu(renderer_bytes).context("Police actual renderer coordinators/pose capacities")?;
        let mut track_credit=cache.reserve_temporary_cpu(sop_world::police_tracks::PREPARATION_BYTES).context("Police genuine trackNear cold input")?;
        let raw=FetchAssets(map_base.to_owned()).read_limited("lines.json",None,sop_world::police_tracks::READ_BYTES,false).await?.context("Police actual selected-map tram lines")?;
        let tracks=sop_world::police_tracks::PreparedTracks::prepare(index,&raw)?;drop(raw);
        track_credit.shrink_to(tracks.retained_bytes()-size_of::<sop_world::police_tracks::PreparedTracks>())?;
        Ok(Arc::new(Self{models,tracks,map:Arc::downgrade(index),_renderer:renderer,_credit:credit,_tracks:track_credit}))
    }
    pub fn owns(&self,index:&Arc<MapIndex>)->bool{self.map.ptr_eq(&Arc::downgrade(index))}
    pub(super) fn index(&self)->Result<Arc<MapIndex>>{self.map.upgrade().context("same Police actual map lifetime")}
    pub fn bytes(&self)->usize{self._credit.bytes()+self._renderer.bytes()+self._tracks.bytes()}
    /// Full future residents are paid once by the existing Source actor owner.
    /// Each immutable upload and pose replacement separately prepays its real
    /// transient bank/copy before preparation and releases only after Queue ACK.
    pub fn gpu_bytes(&self,r:&sop_render::Renderer,air_capacity:usize,people:[usize;2])->Result<usize>{
        let mut bytes=r.police_cars_gpu_bytes(&self.models.bodies)?;
        let mut roles=0u64;
        for (role,room) in self.models.roles().iter().zip(people){roles=roles.checked_add(r.source_police_people_gpu_bytes(role,room)?.total()).context("whole Police roles invoice")?;}
        let queue=2*1024*sop_render::city_avatars::PACKED_POSE_BYTES as u64;
        ensure!(roles.checked_add(queue).is_some_and(|n|n<=64*1024*1024),"whole Police roles current/recurring Queue family guard");
        bytes=bytes.checked_add(roles).and_then(|b|b.checked_add(r.police_air_gpu_bytes(&self.models.air,air_capacity).ok()?)).context("whole Police residents invoice")?;
        usize::try_from(bytes).context("Police GPU host address width")
    }
    pub async fn prepare_gpu(&self,cache:&Cache<PreparedTile>,r:&mut sop_render::Renderer,air_capacity:usize,people:[usize;2])->Result<()>{
        self.gpu_bytes(r,air_capacity,people)?;
        let upload=crate::source::ActorUpload::new(cache,r,usize::try_from(r.police_cars_gpu_bytes(&self.models.bodies)?)?)?;
        let ready=r.prepare_police_cars(&self.models.bodies).await?;
        r.install_police_cars(ready,&self.models.bodies)?;upload.acknowledged(r).await?;
        // ACK each actual uniform image/mesh before the next constructor; full
        // pose growth reuses those same immutable models and material bindings.
        for role in self.models.roles(){
            let bytes=usize::try_from(r.source_police_people_gpu_bytes(role,8)?.total())?;
            let upload=crate::source::ActorUpload::new(cache,r,bytes+5376)?;
            let ready=r.prepare_police_people(role).await?;
            r.install_police_people(ready,&role.source)?;upload.acknowledged(r).await?;
        }
        for (role,room) in self.models.roles().iter().zip(people){
            if room==super::INITIAL_POSE_ROOM{continue;}
            let bytes=r.source_police_pose_room_bytes(&role.source,room)?;
            let _cpu=cache.reserve_temporary_cpu(bytes.candidate_cpu).context("Police same-bank pose candidate CPU")?;
            let upload=crate::source::ActorUpload::new(cache,r,usize::try_from(bytes.candidate_gpu.checked_add(bytes.queue_gpu).context("Police pose replacement copy invoice")?)?)?;
            let ready=r.prepare_source_police_pose_room(&role.source,room).await?;
            r.install_source_police_pose_room(&role.source,ready)?;upload.acknowledged(r).await?;
        }
        let upload=crate::source::ActorUpload::new(cache,r,usize::try_from(r.police_air_gpu_bytes(&self.models.air,air_capacity)?)?)?;
        let ready=r.prepare_police_air(&self.models.air,air_capacity).await?;
        r.install_police_air(ready,&self.models.air)?;upload.acknowledged(r).await?;
        Ok(())
    }
}

// Cold only: actual canonical model/uniform inputs seal the later ModelIdentity.
fn source_input(path:&str,raw:&[u8])->Result<()>{
    let expected=match path{
        "rocketbox/male-adult-10.glb"=>[0xff,0x41,0x6b,0xd1,0xbd,0xb3,0x50,0x58,0xb0,0x7d,0x0a,0x5e,0x60,0x80,0x3a,0xcd,0x85,0xcb,0x42,0xa4,0xc5,0xfb,0x63,0x21,0x43,0xcb,0x87,0xeb,0x47,0xee,0x8f,0x4a],
        "rocketbox/female-adult-05.glb"=>[0x13,0x89,0xb6,0x5a,0xfc,0x5c,0x0f,0x2e,0x73,0x4e,0x67,0x3a,0x66,0xfe,0xa8,0x78,0x72,0x5d,0x2d,0xc1,0xf3,0x75,0x52,0xe6,0x50,0x5c,0xfc,0xce,0x5a,0xfa,0x56,0x9f],
        "rocketbox/police-male-adult-10.ktx2"=>[0x5b,0x16,0x1f,0x33,0x18,0x10,0x63,0x68,0xa2,0x3a,0x17,0x8f,0xf1,0x83,0x48,0x0b,0xb7,0xd6,0x5b,0xf0,0x75,0x04,0x57,0x58,0x57,0x10,0x14,0x55,0xa7,0x13,0x61,0x22],
        "rocketbox/police-female-adult-05.ktx2"=>[0xaf,0x53,0xb8,0x1d,0x09,0xa6,0x73,0xa6,0x08,0xd0,0x94,0x31,0x38,0xa2,0x4c,0x61,0x04,0xa0,0xf9,0x1a,0x35,0x95,0x0b,0x78,0xb8,0x27,0x19,0xc6,0xa1,0xf9,0x5f,0x71],
        _=>return Ok(()), // Cars/air retain their existing prepared-bank source hashes.
    };
    ensure!(sop_world::asset_hash::sha256(raw)==expected,"actual Source Police model/uniform input changed: {path}");Ok(())
}
