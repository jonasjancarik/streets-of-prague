//! Local desktop narration. One worker owns the child and never receives
//! game state. Only the newest pending text for each live region survives.
#![cfg_attr(windows, allow(dead_code))]
use sop_app::persistence::preferences::Lang;
use std::{
    collections::VecDeque,
    io::{self, Write},
    process::{Child, Command, Stdio},
    sync::{Arc, Condvar, Mutex},
    thread::{self, JoinHandle},
    time::{Duration, Instant},
};

#[derive(Default)]
struct Queue {
    pending: VecDeque<(&'static str, String)>,
    generation: u64,
    closed: bool,
    cs: bool,
}

impl Queue {
    fn clear(&mut self) {
        self.generation = self.generation.wrapping_add(1);
        self.pending.clear();
    }

    fn push(&mut self, id: &'static str, text: &str) {
        self.pending.retain(|(region, _)| *region != id);
        // Keep OS speech control sequences in names and search text literal.
        let line = text[..text.floor_char_boundary(2048)].replace(['[', ']', '\0'], " ");
        if matches!(id, "sop.panel" | "sop.corner" | "sop.directions") {
            self.pending.push_front((id, line));
        } else {
            self.pending.push_back((id, line));
        }
    }
}

type Shared = Arc<(Mutex<Queue>, Condvar)>;

pub(super) struct Link {
    queue: Shared,
    worker: Option<JoinHandle<()>>,
    enabled: bool,
    cs: bool,
    last: [Option<u8>; 2],
}

impl Link {
    pub(super) fn open() -> Option<Self> {
        if std::env::var("SOP_NARRATION").as_deref() != Ok("1") {
            return None;
        }
        let queue = Shared::default();
        let receiver = queue.clone();
        let worker = thread::Builder::new()
            .name("sop-narration".into())
            .spawn(move || run(receiver))
            .inspect_err(|e| tracing::warn!(%e, "could not start narration"))
            .ok()?;
        Some(Self {
            queue,
            worker: Some(worker),
            enabled: false,
            cs: false,
            last: [None; 2],
        })
    }

    pub(super) fn language(&mut self, lang: Lang) {
        let cs = lang == Lang::Cs;
        if cs != self.cs {
            self.cs = cs;
            self.last = [None; 2];
            let mut queue = self.queue.0.lock().unwrap();
            queue.clear();
            queue.cs = cs;
            self.queue.1.notify_one();
        }
    }

    pub(super) fn begin(&mut self, enabled: bool) -> bool {
        let enabled = enabled && self.worker.as_ref().is_some_and(|w| !w.is_finished());
        if self.enabled && !enabled {
            self.last = [None; 2];
            self.queue.0.lock().unwrap().clear();
            self.queue.1.notify_one();
        }
        self.enabled = enabled;
        enabled
    }

    pub(super) fn gauges(&mut self, value: sop_render::HudFeedback) {
        if !self.enabled {
            return;
        }
        let next = [value.hp, value.tank];
        for (i, id, en, cs) in [
            (0, "sop.hp", "Health", "Zdraví"),
            (1, "sop.tank", "Water", "Voda"),
        ] {
            if let Some(n) = next[i]
                && self.last[i] != Some(n)
            {
                let name = if self.cs { cs } else { en };
                notify(self, id, &format!("{name} {n}%"));
            }
        }
        self.last = next;
    }
}

pub(super) fn notify(link: &Link, id: &'static str, line: &str) {
    if link.enabled {
        link.queue.0.lock().unwrap().push(id, line);
        link.queue.1.notify_one();
    }
}

impl Drop for Link {
    fn drop(&mut self) {
        self.queue.0.lock().unwrap().closed = true;
        self.queue.1.notify_one();
        if let Some(worker) = self.worker.take() {
            let _ = worker.join();
        }
    }
}

fn speak(cs: bool, text: &str) -> io::Result<Child> {
    let mut cmd = if cfg!(target_os = "macos") {
        let mut cmd = Command::new("/usr/bin/say");
        cmd.args(["-f", "-"]);
        cmd
    } else {
        let mut cmd = Command::new("espeak-ng");
        cmd.args(["--stdin", "-v", if cs { "cs" } else { "en" }]);
        cmd
    };
    let mut child = cmd
        .stdin(Stdio::piped())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .spawn()?;
    let result = child.stdin.take().unwrap().write_all(text.as_bytes());
    if let Err(e) = result {
        stop(&mut child);
        return Err(e);
    }
    Ok(child)
}

fn stop(child: &mut Child) {
    let _ = child.kill();
    let _ = child.wait();
}

fn run(shared: Shared) {
    loop {
        let (region, text, generation, cs) = {
            let queue = shared.0.lock().unwrap();
            let mut queue = shared
                .1
                .wait_while(queue, |q| !q.closed && q.pending.is_empty())
                .unwrap();
            if queue.closed {
                return;
            }
            let (region, text) = queue.pending.pop_front().unwrap();
            (region, text, queue.generation, queue.cs)
        };
        let mut child = match speak(cs, &text) {
            Ok(child) => child,
            Err(e) => {
                tracing::warn!(%e, "local narration unavailable");
                return;
            }
        };
        let started = Instant::now();
        loop {
            match child.try_wait() {
                Ok(Some(status)) if status.success() => break,
                Ok(Some(status)) => {
                    tracing::warn!(%status, "local narration failed");
                    return;
                }
                Err(_) => {
                    stop(&mut child);
                    return;
                }
                Ok(None) => {}
            }
            let queue = shared.0.lock().unwrap();
            let interrupt = queue.closed
                || queue.generation != generation
                || started.elapsed() > Duration::from_secs(90)
                || queue.pending.iter().any(|(id, _)| {
                    *id == "sop.panel"
                        || (*id == region && matches!(region, "sop.corner" | "sop.directions"))
                });
            if interrupt {
                drop(queue);
                stop(&mut child);
                break;
            }
            drop(
                shared
                    .1
                    .wait_timeout(queue, Duration::from_millis(40))
                    .unwrap(),
            );
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn speech_coalesces_by_region_and_cancels_across_focus_changes() {
        let mut q = Queue::default();
        q.push("sop.money", "20");
        q.push("sop.panel", "Praha [[rate 1]]");
        q.push("sop.money", "30");
        assert_eq!(q.pending.len(), 2);
        assert!(!q.pending[0].1.contains('['));
        assert_eq!(q.pending[1].1, "30");
        q.clear();
        assert_eq!(q.generation, 1);
        assert!(q.pending.is_empty());
    }
}
