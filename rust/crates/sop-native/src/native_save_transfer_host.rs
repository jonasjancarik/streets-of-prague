//! One linear transfer owner. Main proves actual menu/profile eligibility,
//! owns OS UI and waits for worker receipts before retiring a scene/profile.
use crate::{
    native_save_transfer::{self as ui, Panel},
    saves::transfer::{Error, Export, Import},
};
use sop_app::persistence::preferences::Lang;
use sop_world::MapIndex;
use std::{
    panic::{AssertUnwindSafe, catch_unwind},
    path::{Path, PathBuf},
    sync::{
        Arc,
        atomic::{AtomicBool, Ordering},
    },
};
use tokio::{runtime::Handle, task::JoinHandle};

#[derive(Clone, Copy, Debug, PartialEq, Eq, serde::Serialize)]
pub enum Kind {
    ImportRead,
    ExportRead,
    Committed,
    Exported,
}
#[derive(Clone, Debug, PartialEq, Eq)]
struct Context {
    serial: u64,
    epoch: u32,
    profile: PathBuf,
}
pub enum Payload {
    ImportRead(Result<Import, Error>),
    ExportRead(Result<Export, Error>, Option<PathBuf>),
    Committed(Result<String, Error>),
    Exported(Result<(), Error>),
    Cancelled(Kind),
}
impl Payload {
    fn kind(&self) -> Kind {
        match self {
            Self::ImportRead(_) => Kind::ImportRead,
            Self::ExportRead(..) => Kind::ExportRead,
            Self::Committed(_) => Kind::Committed,
            Self::Exported(_) => Kind::Exported,
            Self::Cancelled(k) => *k,
        }
    }
}
/// Internal event payload; deliberately not Serialize (contains opaque source
/// documents and private paths). Callback posts exactly one event, then returns.
pub struct Completion {
    pub serial: u64,
    pub epoch: u32,
    pub profile: PathBuf,
    pub payload: Payload,
}
impl Completion {
    fn new(context: Context, payload: Payload) -> Self {
        Self {
            serial: context.serial,
            epoch: context.epoch,
            profile: context.profile,
            payload,
        }
    }
    fn matches(&self, context: &Context) -> bool {
        self.serial == context.serial
            && self.epoch == context.epoch
            && self.profile == context.profile
    }
}
struct Pending {
    context: Context,
    kind: Kind,
    cancel: Arc<AtomicBool>,
    _job: JoinHandle<()>,
}
enum Flow {
    Preview(Context),
    Destination(Context),
}
pub struct Destination {
    context: Context,
    export: Export,
    explicit: Option<PathBuf>,
}
impl Destination {
    pub fn explicit_destination(&self) -> Option<&Path> {
        self.explicit.as_deref()
    }
}
pub enum Effect {
    None,
    WriteFailed,
    Imported(String),
    ChooseDestination(Destination),
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum StartError {
    Busy,
    Limit,
    Stale,
}
#[derive(Default)]
pub struct State {
    panel: Panel,
    serial: u64,
    pending: Option<Pending>,
    flow: Option<Flow>,
    last_imported_slot: Option<String>,
}
impl State {
    pub fn set_language(&mut self, lang: Lang) {
        self.panel.set_language(lang);
    }
    pub fn rows(&mut self) -> &[String] {
        self.panel.rows()
    }
    pub fn pointer_footer(&self, row: usize) -> Option<&str> {
        self.panel.pointer_footer(row)
    }
    pub fn is_open(&self) -> bool {
        self.panel.is_open()
    }
    pub fn busy(&self) -> bool {
        self.pending.is_some() || matches!(self.flow, Some(Flow::Destination(_)))
    }
    pub fn status(&self) -> serde_json::Value {
        serde_json::json!({"state":self.panel.status(),"busy":self.busy(),"request_generation":self.serial,
            "last_imported_slot":self.last_imported_slot,"job":self.pending.as_ref().map(|p|p.kind),
            "choosing_destination":matches!(self.flow,Some(Flow::Destination(_)))})
    }
    fn fresh(&mut self, epoch: u32, profile: PathBuf) -> Result<Context, StartError> {
        self.serial = self.serial.checked_add(1).ok_or(StartError::Limit)?;
        Ok(Context {
            serial: self.serial,
            epoch,
            profile,
        })
    }
    fn available(&self) -> Result<(), StartError> {
        if self.pending.is_some() || self.flow.is_some() || self.panel.is_open() {
            Err(StartError::Busy)
        } else {
            Ok(())
        }
    }
    fn bounds(profile: &Path) -> Result<(), StartError> {
        if profile.as_os_str().len() > 131072 {
            Err(StartError::Limit)
        } else {
            Ok(())
        }
    }
    fn spawn<F, C>(&mut self, context: Context, kind: Kind, runtime: &Handle, work: F, complete: C)
    where
        F: FnOnce() -> Payload + Send + 'static,
        C: FnOnce(Completion) + Send + 'static,
    {
        let cancel = Arc::new(AtomicBool::new(false));
        let flag = cancel.clone();
        let returned = context.clone();
        let read = matches!(kind, Kind::ImportRead | Kind::ExportRead);
        let job = runtime.spawn_blocking(move || {
            let payload = if read && flag.load(Ordering::Acquire) {
                Payload::Cancelled(kind)
            } else {
                catch_unwind(AssertUnwindSafe(work)).unwrap_or(match kind {
                    Kind::ImportRead => Payload::ImportRead(Err(Error::Read)),
                    Kind::ExportRead => Payload::ExportRead(Err(Error::Read), None),
                    Kind::Committed => Payload::Committed(Err(Error::Write)),
                    Kind::Exported => Payload::Exported(Err(Error::Write)),
                })
            };
            // All adapter IO has returned. Drop cancelled read data before
            // posting; native cancellation is never a fabricated source error.
            let payload = if read && flag.load(Ordering::Acquire) {
                drop(payload);
                Payload::Cancelled(kind)
            } else {
                payload
            };
            complete(Completion::new(returned, payload));
        });
        self.pending = Some(Pending {
            context,
            kind,
            cancel,
            _job: job,
        });
    }
    /// Preconditions owned by Main: real Saved Games open/idle/paused, correct
    /// source profile permission, no competing SavedIO/scene transaction.
    #[allow(clippy::too_many_arguments)]
    pub fn begin_import<C>(
        &mut self,
        path: PathBuf,
        index: Arc<MapIndex>,
        paint: String,
        lang: Lang,
        police: bool,
        police_r2: bool,
        epoch: u32,
        profile: PathBuf,
        runtime: &Handle,
        complete: C,
    ) -> Result<(), StartError>
    where
        C: FnOnce(Completion) + Send + 'static,
    {
        self.available()?;
        Self::bounds(&profile)?;
        if path.as_os_str().len() > 131072 || paint.len() > 4096 {
            return Err(StartError::Limit);
        }
        let context = self.fresh(epoch, profile)?;
        self.panel.set_language(lang);
        assert!(self.panel.begin_read(true));
        self.spawn(
            context,
            Kind::ImportRead,
            runtime,
            move || Payload::ImportRead(Import::read_with_police_backend(&path, &index, &paint, lang, police, police_r2)),
            complete,
        );
        Ok(())
    }
    /// `slot` comes from actual Panel::export_selected; explicit destination is
    /// supplied only by the scripted diagnostic, not inferred from a directory.
    #[allow(clippy::too_many_arguments)]
    pub fn begin_export<C>(
        &mut self,
        slot: String,
        explicit: Option<PathBuf>,
        epoch: u32,
        profile: PathBuf,
        runtime: &Handle,
        complete: C,
    ) -> Result<(), StartError>
    where
        C: FnOnce(Completion) + Send + 'static,
    {
        self.available()?;
        Self::bounds(&profile)?;
        if slot.len() > 128
            || explicit
                .as_ref()
                .is_some_and(|p| p.as_os_str().len() > 131072)
        {
            return Err(StartError::Limit);
        }
        let context = self.fresh(epoch, profile.clone())?;
        self.spawn(
            context,
            Kind::ExportRead,
            runtime,
            move || Payload::ExportRead(Export::read(&profile, &slot), explicit),
            complete,
        );
        Ok(())
    }
    /// Does not clear a newer pending job on any foreign/stale receipt. A
    /// matching old-scene job is drained, but cannot install its result.
    pub fn ack(
        &mut self,
        completion: Completion,
        current_epoch: u32,
        current_profile: &Path,
    ) -> Effect {
        let Some(pending) = &self.pending else {
            return Effect::None;
        };
        if !completion.matches(&pending.context) || completion.payload.kind() != pending.kind {
            return Effect::None;
        }
        let pending = self.pending.take().unwrap();
        if pending.cancel.load(Ordering::Acquire)
            || completion.epoch != current_epoch
            || completion.profile != current_profile
        {
            self.flow = None;
            self.panel.dismiss();
            return Effect::None;
        }
        match completion.payload {
            Payload::ImportRead(result) => {
                if result.is_ok() {
                    self.flow = Some(Flow::Preview(pending.context));
                }
                self.panel.install(result);
                Effect::None
            }
            Payload::ExportRead(result, explicit) => match result {
                Ok(export) => {
                    self.flow = Some(Flow::Destination(pending.context.clone()));
                    Effect::ChooseDestination(Destination {
                        context: pending.context,
                        export,
                        explicit,
                    })
                }
                Err(error) => {
                    self.panel.report_export(Err(error));
                    Effect::None
                }
            },
            Payload::Committed(result) => {
                let slot = result.as_ref().ok().cloned();
                self.panel.finish(result);
                self.flow = None;
                if let Some(slot) = slot {
                    self.last_imported_slot = Some(slot.clone());
                    Effect::Imported(slot)
                } else {
                    Effect::WriteFailed
                }
            }
            Payload::Exported(result) => {
                self.flow = None;
                let failed = result.is_err();
                self.panel.report_export(result);
                if failed { Effect::WriteFailed } else { Effect::None }
            }
            Payload::Cancelled(_) => {
                self.flow = None;
                self.panel.dismiss();
                Effect::None
            }
        }
    }
    /// Cancel only reads/previews/results/OS selection. Retain actual pending
    /// read ownership until acknowledgement; writes cannot be cancelled.
    pub fn cancel_read(&mut self) -> bool {
        if let Some(pending) = &self.pending {
            if matches!(pending.kind, Kind::Committed | Kind::Exported) {
                return false;
            }
            pending.cancel.store(true, Ordering::Release);
        }
        self.flow = None;
        self.panel.dismiss();
        true
    }
    #[allow(clippy::too_many_arguments)]
    pub fn input<C>(
        &mut self,
        key: ui::Key,
        at_millis: u64,
        current_epoch: u32,
        current_profile: &Path,
        runtime: &Handle,
        complete: C,
    ) -> Result<Effect, StartError>
    where
        C: FnOnce(Completion) + Send + 'static,
    {
        if key == ui::Key::Cancel {
            self.cancel_read();
            return Ok(Effect::None);
        }
        if self.pending.is_some() {
            return Ok(Effect::None);
        }
        if let Some(Flow::Preview(context)) = &self.flow
            && (context.epoch != current_epoch || context.profile != current_profile)
        {
            return Err(StartError::Stale);
        }
        if self.serial == u64::MAX && matches!(self.flow, Some(Flow::Preview(_))) {
            return Err(StartError::Limit);
        }
        match self.panel.input(key) {
            ui::Action::Commit(import) => {
                let Some(Flow::Preview(previous)) = self.flow.take() else {
                    unreachable!("host alone owns panel")
                };
                let context = self.fresh(previous.epoch, previous.profile.clone())?;
                self.spawn(
                    context,
                    Kind::Committed,
                    runtime,
                    move || Payload::Committed(import.commit(&previous.profile, at_millis)),
                    complete,
                );
                Ok(Effect::None)
            }
            ui::Action::Close => {
                self.flow = None;
                Ok(Effect::None)
            }
            ui::Action::Consumed => Ok(Effect::None),
        }
    }
    /// Called on the event thread after real Save As (or explicit diagnostic
    /// destination). None is a quiet OS Cancel; no write worker is spawned.
    #[allow(clippy::too_many_arguments)]
    pub fn resolve_destination<C>(
        &mut self,
        destination: Destination,
        selected: Option<PathBuf>,
        current_epoch: u32,
        current_profile: &Path,
        runtime: &Handle,
        complete: C,
    ) -> Result<(), StartError>
    where
        C: FnOnce(Completion) + Send + 'static,
    {
        let Some(Flow::Destination(current)) = &self.flow else {
            return Err(StartError::Stale);
        };
        if self.pending.is_some() || current != &destination.context {
            return Err(StartError::Stale);
        }
        if current.epoch != current_epoch || current.profile != current_profile {
            self.flow = None;
            return Err(StartError::Stale);
        }
        if selected
            .as_ref()
            .is_some_and(|p| p.as_os_str().len() > 131072)
            || (selected.is_some() && self.serial == u64::MAX)
        {
            self.flow = None;
            self.panel.report_export(Err(Error::Limit));
            return Err(StartError::Limit);
        }
        if selected.is_none() {
            self.flow = None;
            return Ok(());
        }
        let context = self.fresh(current_epoch, current_profile.to_owned())?;
        self.flow = None;
        let selected = selected.unwrap();
        let profile = destination.context.profile;
        self.spawn(
            context,
            Kind::Exported,
            runtime,
            move || Payload::Exported(destination.export.write_to(&selected, &profile)),
            complete,
        );
        Ok(())
    }
    /// Actual OS dialog failure is a visible export error, never quiet Cancel.
    /// The private token binds it to the prepared export; no worker is started.
    pub fn fail_destination(
        &mut self,
        destination: Destination,
        current_epoch: u32,
        current_profile: &Path,
        error: Error,
    ) -> Result<(), StartError> {
        let Some(Flow::Destination(current)) = &self.flow else {
            return Err(StartError::Stale);
        };
        if self.pending.is_some() || current != &destination.context {
            return Err(StartError::Stale);
        }
        if current.epoch != current_epoch || current.profile != current_profile {
            self.flow = None;
            return Err(StartError::Stale);
        }
        self.flow = None;
        self.panel.report_export(Err(error));
        Ok(())
    }
}
impl Drop for State {
    fn drop(&mut self) {
        if let Some(pending) = &self.pending {
            pending.cancel.store(true, Ordering::Release);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn adapter_unwind_posts_one_typed_receipt_after_work_has_unwound() {
        let runtime = tokio::runtime::Builder::new_current_thread()
            .build()
            .unwrap();
        for kind in [Kind::ImportRead, Kind::Committed, Kind::Exported] {
            let mut state = State::default();
            if kind == Kind::ImportRead {
                state.panel.begin_read(true);
            }
            let context = state.fresh(1, PathBuf::from("unused-profile")).unwrap();
            let (tx, rx) = std::sync::mpsc::channel();
            state.spawn(
                context,
                kind,
                runtime.handle(),
                || panic!("injected adapter unwind"),
                move |c| tx.send(c).unwrap(),
            );
            let c = rx.recv_timeout(std::time::Duration::from_secs(5)).unwrap();
            assert!(matches!(
                c.payload,
                Payload::ImportRead(Err(Error::Read)) | Payload::Exported(Err(Error::Write)) | Payload::Committed(Err(Error::Write))
            ));
            let effect = state.ack(c, 1, Path::new("unused-profile"));
            assert_eq!(matches!(effect, Effect::WriteFailed), kind != Kind::ImportRead);
            assert!(!state.busy());
            // Only a real preview confirmation puts the import panel into Writing.
            if kind != Kind::Committed { assert!(state.is_open()); }
        }
    }
}
