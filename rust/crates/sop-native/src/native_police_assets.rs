//! Actual source police body/role assets. CPU readiness never stands in for GPU.
use anyhow::{Context, Result, ensure};
use sop_world::{
    AssetSource,
    models::{
        avatar::{MAX_FOREGROUND_AVATAR_CPU_BYTES, PreparedAvatar},
        police::PreparedPolice,
    },
};
use std::{ops::AsyncFn,sync::Arc};
pub struct Assets {
    pub air: sop_world::models::police_air::PreparedPoliceAir,
    pub air_body:sop_world::models::police_air::BodySource,
    pub bodies: PreparedPolice,
    pub officer: PreparedAvatar,
    pub female_officer: PreparedAvatar,
}
impl Assets {
    pub async fn prepare(source: &impl AssetSource) -> Result<Arc<Self>> {
        Self::prepare_with_read(&async |path:&str,_remaining:usize|source.read(path).await).await
    }
    /// Same constructor and read order; portable hosts enforce the actual
    /// remaining encoded capacity before their fetch allocates its buffer.
    pub async fn prepare_with_read(read:&impl AsyncFn(&str,usize)->Result<Vec<u8>>)->Result<Arc<Self>>{
        let mut encoded = 16 * 1024 * 1024;
        let cars = input(read, "cars.glb", &mut encoded).await?;
        ensure!(
            cars.capacity() <= 16 * 1024 * 1024,
            "police encoded car allocation"
        );
        let bodies = PreparedPolice::prepare(&cars)?;
        #[cfg(not(target_arch="wasm32"))]
        let bodies=bodies.with_street_forms(&cars)?;
        drop(cars);
        encoded = 16 * 1024 * 1024;
        let glb = input(read, "rocketbox/male-adult-10.glb", &mut encoded).await?;
        let uniform = input(read, "rocketbox/police-male-adult-10.ktx2", &mut encoded).await?;
        let motion = input(read, "rocketbox/clips.bin", &mut encoded).await?;
        let actions = input(read, "rocketbox/actions.bin", &mut encoded).await?;
        ensure!(
            [
                glb.capacity(),
                uniform.capacity(),
                motion.capacity(),
                actions.capacity()
            ]
            .into_iter()
            .try_fold(0usize, usize::checked_add)
            .is_some_and(|n| n <= 16 * 1024 * 1024),
            "police encoded role allocation"
        );
        let officer = PreparedAvatar::prepare_police(&glb, &uniform, &motion, &actions)?;
        drop(glb);
        drop(uniform);
        let female_glb = input(read, "rocketbox/female-adult-05.glb", &mut encoded).await?;
        let female_uniform = input(
            read,
            "rocketbox/police-female-adult-05.ktx2",
            &mut encoded,
        )
        .await?;
        let female_officer = PreparedAvatar::prepare_police_member(
            1,
            &female_glb,
            &female_uniform,
            &motion,
            &actions,
        )?;
        drop(female_glb);drop(female_uniform);drop(motion);drop(actions);
        let mut air_encoded=1024*1024;
        let air_glb=input(read,"helicopters.glb",&mut air_encoded).await?;
        let air=sop_world::models::police_air::PreparedPoliceAir::prepare(&air_glb)?;
        let air_body=air.body_source(&air_glb)?;
        Ok(Arc::new(Self {
            air,
            air_body,
            bodies,
            officer,
            female_officer,
        }))
    }
    pub fn role(&self, member: usize) -> &PreparedAvatar {
        if member.is_multiple_of(2) {
            &self.officer
        } else {
            &self.female_officer
        }
    }
    pub fn roles(&self) -> [&PreparedAvatar; 2] {
        [&self.officer, &self.female_officer]
    }
    pub fn retained_bytes(&self) -> usize {
        std::mem::size_of::<Self>()
            - std::mem::size_of::<PreparedPolice>()
            - 2 * std::mem::size_of::<PreparedAvatar>()
            - std::mem::size_of::<sop_world::models::police_air::PreparedPoliceAir>()
            - std::mem::size_of::<sop_world::models::police_air::BodySource>()
            + self.air.retained_bytes()
            + self.air_body.retained_bytes()
            + self.bodies.retained_bytes()
            + self.officer.retained_bytes()
            + self.female_officer.retained_bytes()
    }
    pub fn staging_bound() -> usize {
        // Sequential role preparation retains body<=16MiB, first role<=64MiB,
        // current role<=64MiB and checked encoded inputs<=16MiB: <=160MiB.
        const _: () = assert!(
            2 * MAX_FOREGROUND_AVATAR_CPU_BYTES
                <= MAX_FOREGROUND_AVATAR_CPU_BYTES + 128 * 1024 * 1024
        );
        const _: () = assert!(
            16*1024*1024+2*MAX_FOREGROUND_AVATAR_CPU_BYTES+sop_world::models::police_air::PREPARATION_BYTES+sop_world::models::police_air::BODY_PREPARATION_BYTES+1024*1024
                <= 16*1024*1024+MAX_FOREGROUND_AVATAR_CPU_BYTES+128*1024*1024
        );
        PreparedPolice::staging_bound()
            + MAX_FOREGROUND_AVATAR_CPU_BYTES
            + 16 * 1024 * 1024
            + 128 * 1024 * 1024
    }
}

async fn input(read:&impl AsyncFn(&str,usize)->Result<Vec<u8>>,path:&str,remaining:&mut usize)->Result<Vec<u8>>{
    let value=read(path,*remaining).await?;
    *remaining = remaining
        .checked_sub(value.capacity())
        .context("police encoded allocation budget")?;
    Ok(value)
}
