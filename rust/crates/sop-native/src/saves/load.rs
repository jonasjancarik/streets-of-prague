//! In-session load preparation. The host retains its live scene until both
//! candidate qualification and exact-source auto persistence have succeeded.
use super::restore::Resume;
use sop_app::{
    persistence::{self, FileStorage, SaveData, Storage},
    progress::Progress,
};
use sop_core::play::{Game, Ground};
use sop_world::MapIndex;
use std::{
    fmt,
    path::{Path, PathBuf},
    sync::Arc,
};
#[derive(Clone, Copy, Debug, PartialEq, Eq, serde::Serialize)]
pub enum Kind {
    NoSave,
    Read,
    Unsupported,
    Write,
}
#[derive(Debug)]
pub enum Error {
    NoSave,
    Read(anyhow::Error),
    Unsupported(anyhow::Error),
    Write(anyhow::Error),
}
impl Error {
    pub fn kind(&self) -> Kind {
        match self {
            Self::NoSave => Kind::NoSave,
            Self::Read(_) => Kind::Read,
            Self::Unsupported(_) => Kind::Unsupported,
            Self::Write(_) => Kind::Write,
        }
    }
    fn read(error: anyhow::Error) -> Self {
        if error.chain().any(|e| e.is::<std::io::Error>()) {
            Self::Read(error)
        } else {
            Self::Unsupported(error)
        }
    }
}
impl fmt::Display for Error {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::NoSave => f.write_str("save slot is absent"),
            Self::Read(e) => write!(f, "read save: {e:#}"),
            Self::Unsupported(e) => write!(f, "load is not admitted: {e:#}"),
            Self::Write(e) => write!(f, "write loaded auto save: {e:#}"),
        }
    }
}
impl std::error::Error for Error {
    fn source(&self) -> Option<&(dyn std::error::Error + 'static)> {
        match self {
            Self::NoSave => None,
            Self::Read(e) | Self::Unsupported(e) | Self::Write(e) => Some(e.as_ref()),
        }
    }
}
/// Worker-only: one source slot read, migration, typed numeric preparation and
/// actual native model/weather admission. No write or live-scene mutation.
#[allow(dead_code,reason="Legacy read adapter remains default-strict outside the opt-in police host")]
pub fn read(root: &Path, slot: &str, index: &MapIndex, paint: &str) -> Result<Resume, Error> {
    read_with_police(root,slot,index,paint,false)
}
pub fn read_with_police(root:&Path,slot:&str,index:&MapIndex,paint:&str,police:bool)->Result<Resume,Error>{read_with_police_backend(root,slot,index,paint,police,false)}
pub fn read_with_police_backend(root:&Path,slot:&str,index:&MapIndex,paint:&str,police:bool,r2:bool)->Result<Resume,Error>{
    read_revision(root, slot, index, paint, police, r2, None)
}
pub fn read_listed(root: &Path, slot: &str, index: &MapIndex, paint: &str, police: bool, r2: bool, revision: [u8; 32]) -> Result<Resume, Error> {
    read_revision(root, slot, index, paint, police, r2, Some(revision))
}
fn read_revision(root: &Path, slot: &str, index: &MapIndex, paint: &str, police: bool, r2: bool, revision: Option<[u8; 32]>) -> Result<Resume, Error> {
    let resume = Resume::read_revision(root, slot, index, Some(paint), revision)
        .map_err(Error::read)?
        .ok_or(Error::NoSave)?.with_police(police).with_r2_police(r2);
    resume.qualify(paint).map_err(Error::Unsupported)?;
    Ok(resume)
}
pub struct Prepared {
    pub game: Game,
    pub progress: Progress,
    pub data: Arc<SaveData>,
    pub had_car: bool,
    pub police_heat:f64,
    pub constructor_choice:Option<super::constructor::Choice>,
    #[allow(
        dead_code,
        reason = "Typed station seed awaits integration-owner host wiring"
    )]
    pub remembered_station: super::radio::Remembered,
}
/// Pure typed application on caller-owned fresh state after actual destination
/// collision readiness. Use the worker-qualified Resume returned by read. This
/// does no storage, JSON decoding, asset creation or old-scene retirement.
pub fn prepare(
    resume: Resume,
    mut game: Game,
    mut progress: Progress,
    foot: [f64; 2],
    ground: &impl Ground,
) -> Result<Prepared, Error> {
    if !foot.into_iter().all(f64::is_finite) || !ground.ready(foot[0], foot[1]) {
        return Err(Error::Unsupported(anyhow::anyhow!(
            "restore destination is not ready"
        )));
    }
    let had_car = resume.plan.car.is_some();
    let remembered_station = resume.remembered_station;
    let police_heat=resume.police_heat();
    let data = resume
        .apply(&mut game, &mut progress, foot, ground)
        .map_err(Error::Unsupported)?;
    Ok(Prepared {
        game,
        progress,
        data,
        had_car,
        remembered_station,
        police_heat,
        constructor_choice:None,
    })
}
/// Explicit opt-in output: the host must attach/adopt the cycle before using
/// `prepared` as a committed scene. Existing prepare/apply APIs refuse cycles.
#[allow(
    dead_code,
    reason = "Opt-in mounted-cycle load awaits host ownership adoption"
)]
pub struct CyclePrepared {
    pub prepared: Prepared,
    pub cycle: super::cycle::Restored,
}
#[allow(
    dead_code,
    reason = "Opt-in mounted-cycle load awaits host ownership adoption"
)]
pub fn prepare_cycle(
    mut resume: Resume,
    mut game: Game,
    mut progress: Progress,
    foot: [f64; 2],
    ground: &impl Ground,
) -> Result<CyclePrepared, Error> {
    if !foot.into_iter().all(f64::is_finite) || !ground.ready(foot[0], foot[1]) {
        return Err(Error::Unsupported(anyhow::anyhow!(
            "restore destination is not ready"
        )));
    }
    let constructor_choice = resume.take_constructor_choice();
    let remembered_station = resume.remembered_station;
    let police_heat=resume.police_heat();
    let (data, cycle) = resume
        .apply_cycle(&mut game, &mut progress, foot, ground)
        .map_err(Error::Unsupported)?;
    Ok(CyclePrepared {
        prepared: Prepared {
            game,
            progress,
            data,
            had_car: true,
            remembered_station,
            police_heat,
            constructor_choice,
        },
        cycle,
    })
}
pub struct AutoWrite {
    root: PathBuf,
    data: Arc<SaveData>,
}
#[allow(dead_code, reason = "Owned Sedan host integration lands separately")]
pub struct OwnedFourWheelPrepared {
    pub prepared: Prepared,
    pub vehicle: super::four_wheel::Restored,
}
#[allow(dead_code, reason = "Owned Sedan host integration lands separately")]
pub fn prepare_owned_four_wheel(
    mut resume: Resume,
    mut game: Game,
    mut progress: Progress,
    foot: [f64; 2],
    ground: &impl Ground,
) -> Result<OwnedFourWheelPrepared, Error> {
    if !foot.into_iter().all(f64::is_finite) || !ground.ready(foot[0], foot[1]) {
        return Err(Error::Unsupported(anyhow::anyhow!(
            "restore destination is not ready"
        )));
    }
    let remembered_station = resume.remembered_station;
    let police_heat=resume.police_heat();
    let constructor_choice=resume.take_constructor_choice();
    let (data, vehicle) = resume
        .apply_owned_four_wheel(&mut game, &mut progress, foot, ground)
        .map_err(Error::Unsupported)?;
    Ok(OwnedFourWheelPrepared {
        prepared: Prepared {
            game,
            progress,
            data,
            had_car: true,
            remembered_station,
            police_heat,
            constructor_choice,
        },
        vehicle,
    })
}
impl Prepared {
    /// Only a cheap immutable document reference crosses to the write worker.
    /// The host retains this entire candidate until the matching success event.
    pub fn auto_job(&self, root: PathBuf) -> AutoWrite {
        AutoWrite {
            root,
            data: self.data.clone(),
        }
    }
}
impl AutoWrite {
    /// Worker-only. The caller serializes profile writes and checks its own
    /// request/scene generation before installing Prepared. No hidden retry.
    pub fn run(self) -> Result<Arc<SaveData>, Error> {
        let mut store = FileStorage::open(&self.root).map_err(|e| Error::Write(e.into()))?;
        write_auto(&mut store, &self.data)?;
        Ok(self.data)
    }
}
/// Shared worker operation, also permits scoped storage-fault injection. It
/// writes the exact loaded/migrated source document, never a new capture of
/// normalized live vitals, current timestamp, preferences or transient state.
pub fn write_auto<S: Storage>(store: &mut S, data: &SaveData) -> Result<(), Error>
where
    S::Error: std::error::Error + Send + Sync + 'static,
{
    let encoded = persistence::encode(data).map_err(|e| Error::Write(e.into()))?;
    store
        .set_item(&persistence::key("auto"), &encoded)
        .map_err(|e| Error::Write(e.into()))
}
#[cfg(test)]
#[path = "load/tests.rs"]
mod tests;
