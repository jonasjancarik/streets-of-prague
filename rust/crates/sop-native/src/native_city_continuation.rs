//! One Main-owned continuation of an already-consumed Game/Scene prefix.
//! Each Source consumer retains its own opaque choice/contact cursor.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Phase {
    Medical,
    #[allow(
        dead_code,
        reason = "The peer-owned actual ejection continuation installs this same agreed phase"
    )]
    Contacts,
}
#[derive(Clone, Copy, Debug)]
pub(crate) struct CityContinuation {
    pub epoch: u32,
    pub dt: f64,
    pub phase: Phase,
}
