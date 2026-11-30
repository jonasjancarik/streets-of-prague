//! Ordered actual NativeMotion body contacts into the existing source crash
//! backend. This owns no movement, audio context, clock, RNG, or recordings.
use super::native_motion::{ContactEvent, Key};
use crate::audio;
use sop_app::sound::EventStamp;
const EVENTS: usize = 4096;
#[derive(Clone, Copy, Debug, Default, serde::Serialize)]
pub struct Receipt {
    pub observed: u64,
    pub skipped: u64,
    pub queued: u64,
    pub recorded: u64,
    pub procedural: u64,
    pub suppressed: u64,
    pub rejected: u64,
    pub invalid: u64,
    pub no_device: u64,
    pub duplicate: bool,
    pub refused: bool,
}
#[derive(Default)]
pub struct State {
    step: Option<EventStamp>,
    total: Receipt,
    last: Option<Receipt>,
    duplicate_steps: u64,
    refused_steps: u64,
    last_input: Option<audio::CrashInput>,
    last_submit: Option<audio::CrashSubmission>,
}
impl State {
    /// Call once after a successful actual contact pass, in source order after
    /// traffic toots. A consumed event never retries on a new device/epoch/Full.
    /// The listener is this native pass's real actor snapshot; per-pair listener
    /// capture is a separate refinement if later moving-actor cases require it.
    pub fn consume_contacts(
        &mut self,
        stamp: EventStamp,
        events: &[ContactEvent],
        foreground_key: u64,
        listener: audio::PassingListener,
        mut sound: Option<&mut audio::Sound>,
    ) -> Receipt {
        let mut r = Receipt::default();
        if self.step.is_some_and(|old| {
            stamp.epoch < old.epoch || (stamp.epoch == old.epoch && stamp.sequence <= old.sequence)
        }) {
            r.duplicate = true;
            self.duplicate_steps = self.duplicate_steps.saturating_add(1);
            self.last = Some(r);
            return r;
        }
        self.step = Some(stamp);
        if events.len() > EVENTS {
            r.refused = true;
            self.refused_steps = self.refused_steps.saturating_add(1);
            self.last = Some(r);
            return r;
        }
        for event in events {
            r.observed += 1;
            // This is the actual source notification flag, not aggregate damage,
            // impulse inference, final actor speed, or collision count.
            if !event.crash {
                r.skipped += 1;
                continue;
            }
            let a = key(event.a, foreground_key);
            let b = key(event.b, foreground_key);
            if a == b
                || !event.contact.impulse
                || event.contact.hit < 1.2
                || ![
                    event.contact.hit,
                    event.contact.point[0],
                    event.contact.point[1],
                    event.mass,
                ]
                .into_iter()
                .all(f64::is_finite)
                || event.mass <= 0.
            {
                r.invalid += 1;
                continue;
            }
            let input = audio::CrashInput {
                a,
                b: Some(b),
                speed: event.contact.hit,
                kind: audio::CrashKind::Car,
                x: event.contact.point[0],
                y: event.contact.point[1],
                mass: event.mass,
            };
            self.last_input = Some(input);
            let Some(sound) = sound.as_deref_mut() else {
                r.no_device += 1;
                continue;
            };
            let result = sound.crash(
                input,
                audio::CrashListener {
                    x: listener.x,
                    y: listener.y,
                    occupied: listener.occupied.map(|c| c.key),
                    right: listener.right,
                },
            );
            match result {
                audio::CrashSubmission::Queued { recorded, .. } => {
                    r.queued += 1;
                    if recorded {
                        r.recorded += 1;
                    } else {
                        r.procedural += 1;
                    }
                }
                audio::CrashSubmission::Suppressed(_) => r.suppressed += 1,
                audio::CrashSubmission::Rejected(_) => r.rejected += 1,
            }
            self.last_submit = Some(result);
        }
        macro_rules! sum {($($field:ident),*)=>{$(self.total.$field=self.total.$field.saturating_add(r.$field);)*}}
        sum!(
            observed, skipped, queued, recorded, procedural, suppressed, rejected, invalid,
            no_device
        );
        self.last = Some(r);
        r
    }
    pub fn last_input(&self) -> Option<audio::CrashInput> {
        self.last_input
    }
    pub fn status(&self, sound: Option<&audio::Sound>) -> serde_json::Value {
        serde_json::json!({"scope":"native_known_body_contacts_per_step_listener","total":self.total,"last":self.last,
            "duplicate_steps":self.duplicate_steps,"refused_steps":self.refused_steps,"event_cap":EVENTS,
            "last_input":self.last_input().map(|i|serde_json::json!({"a":i.a,"b":i.b,"speed":i.speed,"kind":"car","point":[i.x,i.y],"mass":i.mass})),
            "last_submit":self.last_submit.map(|s|format!("{s:?}")),
            "backend":sound.map(|s|{let b=s.crash_stats();serde_json::json!({"slots_full":b.slots_full,"pending_full":b.pending_full,"mixer_full":b.mixer_full,"invalid":b.invalid,"retired":b.retired})}),
            "recordings":sound.map(audio::Sound::crash_recording_readiness)})
    }
}
fn key(key: Key, foreground: u64) -> u64 {
    match key {
        Key::Foreground => foreground,
        Key::City(id) => id.encoded(),
    }
}
#[cfg(test)]
#[path = "native_contact_audio_tests.rs"]
mod tests;
