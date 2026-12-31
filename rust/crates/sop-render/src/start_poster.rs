//! Source portraits.ts dressLoading. Immutable authored pictures, independent
//! of the gameplay RNG and the separately owned dialogue and picker textures.
use crate::{
    canonical_hash::{digest, sha256},
    portraits::{Instance, Level},
};
use anyhow::{Result, ensure};
use sop_core::{season::Name, weather::Kind};
mod look;
pub(crate) use look::Look;
#[cfg(test)]
mod tests;
#[derive(Clone, Copy)]
struct Asset {
    path: &'static str,
    size: (u32, u32),
    length: usize,
    sha: [u8; 32],
    // pipeline/skyline.py, public/skylines/skylines.json: tip and left edge.
    mark: Option<(f32, f32)>,
}
const SKIES: [Asset; 4] = [
    Asset {
        path: "skylines/hradcany.webp",
        size: (2560, 1440),
        length: 399458,
        sha: digest(b"26e1fb1e53bccb1a136c4b058eb4683fe198585f6120675705bf3e493cda0816"),
        mark: Some((0.1207, 0.368)),
    },
    Asset {
        path: "skylines/stare-mesto.webp",
        size: (2560, 1440),
        length: 440664,
        sha: digest(b"591906c4f123e207f367bf1c858ff08274111820dd59e0f8edc24763b91e9160"),
        mark: Some((0.1719, 0.3467)),
    },
    Asset {
        path: "skylines/zizkov.webp",
        size: (2560, 1440),
        length: 1113104,
        sha: digest(b"80868117b2bee17d216e929f865f7ce0a37b0870d5f8f0c7b0af4f4af00d8b4e"),
        mark: Some((0.1322, 0.4671)),
    },
    Asset {
        path: "skylines/jizni-mesto.webp",
        size: (2560, 1440),
        length: 793974,
        sha: digest(b"09c1138b8425fc843320047780d89314b06ed7d2a6feaca8b11e7df5af4ee2e9"),
        mark: None,
    },
];
const CAST: [Asset; 22] = [
    Asset {
        path: "portraits/marek.webp",
        size: (520, 904),
        length: 89522,
        sha: digest(b"196de3409f382397cd6ed563bc0c1a8199d5c52acfca6159095848303bba5679"),
        mark: None,
    },
    Asset {
        path: "portraits/courier.webp",
        size: (587, 978),
        length: 103822,
        sha: digest(b"e3bd73f3059f567e4e5afa031f18b6a8d3a0ddf11770740cf4709ea884b6d11e"),
        mark: None,
    },
    Asset {
        path: "portraits/veteran.webp",
        size: (581, 984),
        length: 105036,
        sha: digest(b"84f9ff0462b597ee97a65d407cc027e5a6bf65481cee547ac696613fdf81cabd"),
        mark: None,
    },
    Asset {
        path: "portraits/tattooed.webp",
        size: (540, 993),
        length: 106840,
        sha: digest(b"45f368b65fc1c7f1c55a2e09d737ada1bee2f6a8e747b20a6ffef2228e82eae4"),
        mark: None,
    },
    Asset {
        path: "portraits/drifter.webp",
        size: (559, 991),
        length: 130112,
        sha: digest(b"6032538badc9f053deb33462de3a9dadc55a065fce98344ecc019363a877b593"),
        mark: None,
    },
    Asset {
        path: "portraits/rocker.webp",
        size: (510, 899),
        length: 83032,
        sha: digest(b"3c1cafebb81650aee264ac9b19a49255393cb5a9813669271b5c59386ae7245f"),
        mark: None,
    },
    Asset {
        path: "portraits/conductor.webp",
        size: (559, 972),
        length: 103172,
        sha: digest(b"215ade11a0f6b2382d2f812e048b2e0b87b9dcd3296749051421f42542a69a5e"),
        mark: None,
    },
    Asset {
        path: "portraits/foreman.webp",
        size: (551, 961),
        length: 126242,
        sha: digest(b"1df7ee7e0fdea0f1cd09207bd4a99125324bed2ac066259a298139639e01d276"),
        mark: None,
    },
    Asset {
        path: "portraits/bouncer.webp",
        size: (587, 992),
        length: 102196,
        sha: digest(b"40d0d4eaebd9958cea4f9ff4aabf10fc57f1037ae2df11f05ceffaa4702fcfe8"),
        mark: None,
    },
    Asset {
        path: "portraits/mechanic.webp",
        size: (567, 986),
        length: 123002,
        sha: digest(b"8b9a89716afabd18e76189f54c617ed7aa7bfc1369af650796bd006268aa3217"),
        mark: None,
    },
    Asset {
        path: "portraits/barmaid.webp",
        size: (502, 995),
        length: 99756,
        sha: digest(b"51a7ff8f4758da8a91ebb18746eb232c3336ee2a872dadcc5145c9f1facbd0b0"),
        mark: None,
    },
    Asset {
        path: "portraits/grandma.webp",
        size: (576, 996),
        length: 155918,
        sha: digest(b"8133381803efb4ccc224046cd28f13ce3f9f04f0aefa5675bf4fea0ed549f952"),
        mark: None,
    },
    Asset {
        path: "portraits/punk.webp",
        size: (568, 1000),
        length: 108110,
        sha: digest(b"fb65bf7d915adf12fac3a7cb015c6a553673006fd878219db72afdead4f46db6"),
        mark: None,
    },
    Asset {
        path: "portraits/inspector.webp",
        size: (535, 972),
        length: 94958,
        sha: digest(b"4da210f6c13dfc88dc133a8f3aaa9191178915c33122b837be4f3ec039ec4414"),
        mark: None,
    },
    Asset {
        path: "portraits/hacker.webp",
        size: (533, 999),
        length: 98200,
        sha: digest(b"6c0f4bf249cd8c7a83cf63ac17e5a971fd62b2ff8020478c0d13abf2a2cb751c"),
        mark: None,
    },
    Asset {
        path: "portraits/boss.webp",
        size: (599, 986),
        length: 80806,
        sha: digest(b"604fbcd1d2796efb77919b34c542c644076c4f82b0e8ad922d818cfbd2bb6911"),
        mark: None,
    },
    Asset {
        path: "portraits/lawyer.webp",
        size: (582, 946),
        length: 92372,
        sha: digest(b"18f5821fd974f2edbd0c81a00cace8263673ed7f23d5c5519d5e27d559d4a711"),
        mark: None,
    },
    Asset {
        path: "portraits/journalist.webp",
        size: (553, 963),
        length: 123174,
        sha: digest(b"59799522d1b5cb4280656116d0e317960158fdd8f9df0716d5d749fd0e572a73"),
        mark: None,
    },
    Asset {
        path: "portraits/policewoman.webp",
        size: (581, 994),
        length: 111630,
        sha: digest(b"df0a46f0bad6ab175725b2c9e4f50b23d108420165cb37914cee74dbe50975ff"),
        mark: None,
    },
    Asset {
        path: "portraits/detective.webp",
        size: (558, 982),
        length: 91374,
        sha: digest(b"5474e22b23b2c00c97a725bbd5482bf1484e9fb57f41df667f53ea9a5d5dfe80"),
        mark: None,
    },
    Asset {
        path: "portraits/paramedic.webp",
        size: (552, 994),
        length: 122292,
        sha: digest(b"452e75c7e9b7c5143554006c10850fbb110dd30770ad3590fc734185e25533b5"),
        mark: None,
    },
    Asset {
        path: "portraits/guard.webp",
        size: (555, 997),
        length: 96362,
        sha: digest(b"89970bf683b7f63dc7905aaa5a3ec3e0c4c68770379f303d259ecd41af85c2ae"),
        mark: None,
    },
];

/// One street from the three cameras, in the order of the cards on the free
/// roam page: from above, third person, first person.
const CAMERAS: [Asset; 3] = [
    Asset {
        path: "start/camera-above.webp",
        size: (600, 1000),
        length: 119908,
        sha: digest(b"6b7991e458d2225d2213b5efcc99746474fdc511546ed2b2ee4c4763957b921a"),
        mark: None,
    },
    Asset {
        path: "start/camera-third.webp",
        size: (600, 1000),
        length: 99130,
        sha: digest(b"c30fe38b49c9bacf24085d19af259e6b279dc261693f27421f0c860c55bff351"),
        mark: None,
    },
    Asset {
        path: "start/camera-first.webp",
        size: (600, 1000),
        length: 97466,
        sha: digest(b"4885fbb5bb17f646a180d80cdc6f4ed1eb3b6dfde4598da8aa5ca0603325164f"),
        mark: None,
    },
];
/// The skyline, three people and three cameras.
pub const FILES: usize = 7;
/// People in the upper row, camera pictures in the lower one.
const ATLAS: (u32, u32) = (1800, 2000);

/// What stands on the open half of the poster.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Side {
    People,
    /// The printed timetable of a mission, drawn by the menu itself.
    Timetable,
    /// The camera cards, with the chosen one.
    Cameras(usize),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Pick {
    sky: usize,
    faces: [usize; 3],
}
impl Pick {
    pub fn draw(mut index: impl FnMut(usize) -> usize) -> Self {
        let sky = index(SKIES.len());
        let mut pool: [usize; CAST.len()] = std::array::from_fn(|i| i);
        let mut n = pool.len();
        let mut alike = false;
        let faces = std::array::from_fn(|_| {
            loop {
                let at = index(n);
                let id = pool[at];
                pool.copy_within(at + 1..n, at);
                n -= 1;
                // Hacker and journalist cannot share a poster.
                if matches!(id, 14 | 17) && std::mem::replace(&mut alike, true) {
                    continue;
                }
                break id;
            }
        });
        Self { sky, faces }
    }
    fn assets(self) -> [Asset; FILES] {
        let [a, b, c] = self.faces;
        let [above, third, first] = CAMERAS;
        [SKIES[self.sky], CAST[a], CAST[b], CAST[c], above, third, first]
    }
    pub fn files(self) -> [(&'static str, usize); FILES] {
        self.assets().map(|a| (a.path, a.length))
    }
    pub fn decode(self, files: &[Vec<u8>; FILES]) -> Result<Sheet> {
        let mut levels = Vec::with_capacity(FILES);
        for (i, (a, bytes)) in self.assets().into_iter().zip(files).enumerate() {
            ensure!(
                a.length == bytes.len() && sha256(bytes) == a.sha,
                "launch illustration {}",
                a.path
            );
            levels.push(crate::portraits::decode_picture(
                bytes,
                a.size,
                a.length,
                (1..4).contains(&i),
            )?);
        }
        Ok(Sheet { pick: self, levels })
    }
}
pub struct Sheet {
    pub(crate) pick: Pick,
    pub(crate) levels: Vec<Level>,
}
#[derive(Clone, Copy)]
pub enum Light {
    Morning,
    Midday,
    Evening,
    Night,
}
#[derive(Clone, Copy)]
pub struct Picture {
    pub extent: [u32; 2],
    pub light: Light,
    pub weather: Kind,
    pub season: Name,
    pub seconds: f32,
    pub reduced_motion: bool,
}

// Solve CSS cubic-bezier time (x) before evaluating progress (y).
fn ease(t: f32, [x1, y1, x2, y2]: [f32; 4]) -> f32 {
    if !(0.0..1.0).contains(&t) || t == 0. {
        return t.clamp(0., 1.);
    }
    let curve = |u: f32, a: f32, b: f32| 3. * u * (1. - u) * ((1. - u) * a + u * b) + u * u * u;
    let (mut lo, mut hi) = (0., 1.);
    for _ in 0..18 {
        let mid = (lo + hi) * 0.5;
        if curve(mid, x1, x2) < t {
            lo = mid;
        } else {
            hi = mid;
        }
    }
    curve((lo + hi) * 0.5, y1, y2)
}
fn alternate(t: f32, duration: f32) -> f32 {
    let u = (t / duration).rem_euclid(2.);
    ease(1. - (1. - u).abs(), [0.42, 0., 0.58, 1.])
}

#[derive(Default)]
struct Motion {
    start: Option<f32>,
    from: Look,
    target: Look,
    shown: Look,
    storm_start: f32,
    title: [f32;2],
    controls:f32,
    to: u32,
    changed: f32,
}
impl Motion {
    fn frame(&mut self, pick: Pick, mut picture: Picture) -> [Instance; 5] {
        let now = picture.seconds;
        picture.seconds = (now - *self.start.get_or_insert(now)).max(0.);
        let mut rows = pick.rows(picture);
        let mode = rows[0].mode;
        // .ls-start uses the CSS default ease after a half-second delay.
        self.controls=if picture.reduced_motion{1.}else{
            ease((picture.seconds-0.5)/0.5,[0.25,0.1,0.25,1.])
        };
        self.title=[0.15,0.27].map(|delay|if picture.reduced_motion{1.}else{
            ease((picture.seconds-delay)/0.6,[0.2,0.8,0.2,1.])
        });
        if self.to/16!=4 && mode/16==4{self.storm_start=now;}
        if self.to==0 || picture.reduced_motion {
            self.target=Look::new(mode);
            self.from=self.target;
            self.to=mode;
        }else if mode != self.to {
            self.from=self.from.blend(self.target,self.amount(now));
            self.target=Look::new(mode);
            self.to = mode;
            self.changed = now;
        }
        self.shown=self.from.blend(self.target,self.amount(now));
        if mode/16==4 && !picture.reduced_motion{
            self.shown.effects[6]=look::flash(now-self.storm_start);
        }
        rows[0].shear = self.amount(now);
        rows
    }
    fn amount(&self, now: f32) -> f32 {
        if self.from == self.target {
            1.
        } else {
            ease((now - self.changed) / 0.8, [0.25, 0.1, 0.25, 1.])
        }
    }
}
/// A picture in the atlas, half a texel inside its edges.
fn slot_uv(x: f32, y: f32, [w, h]: [f32; 2]) -> [f32; 4] {
    let (aw, ah) = (ATLAS.0 as f32, ATLAS.1 as f32);
    [(x + 0.5) / aw, (y + 0.5) / ah, (x + w - 0.5) / aw, (y + h - 0.5) / ah]
}
/// Three slanted pictures over the skyline. The chosen one is in full colour.
fn camera_rows(extent: [u32; 2], chosen: usize, entrance: f32) -> Option<[Instance; 3]> {
    let [w, h] = extent.map(|n| n.max(1) as f32);
    let cards = crate::hud::slant::camera_cards(extent, chosen)?;
    Some(std::array::from_fn(|i| {
        let [l, t, r, b] = cards[i].rect;
        let shift = cards[i].lean * (b - t);
        // The quad holds the whole slanted card.
        let (l, r) = (l - shift * 0.5, r + shift * 0.5);
        let come = crate::hud::slant::settle(entrance * 1.5 - 0.18 * i as f32);
        let off = (1. - come) * 0.6 * w;
        // Cut the picture to the shape of the card, from its middle.
        let (cw, ch) = (r - l, b - t);
        let (iw, ih) = (CAMERAS[i].size.0 as f32, CAMERAS[i].size.1 as f32);
        let scale = (cw / iw).max(ch / ih);
        let (uw, uh) = (cw / scale, ch / scale);
        let mut row = Instance {
            rect: [2. * (l + off) / w - 1., 1. - 2. * t / h, 2. * (r + off) / w - 1., 1. - 2. * b / h],
            uv: slot_uv(i as f32 * 600. + (iw - uw) * 0.5, 1000. + (ih - uh) * 0.5, [uw, uh]),
            color: [cw, ch, shift, if i == chosen { 1. } else { 0. }],
            mode: 3,
            slope: 0.,
            shear: 0.,
            pad: 0,
        };
        if come <= 0. {
            row.rect = [0.; 4];
        }
        row
    }))
}
impl Pick {
    fn sky_rect(self, w: f32, h: f32, pan: f32) -> [f32; 4] {
        let sw = 1.08 * w;
        let cover = (sw / 2560.).max(h / 1440.);
        let (x, y, scale) = if let Some((top, left)) = SKIES[self.sky].mark {
            let tip = 0.07 * h;
            let x = 0.51 * w;
            let scale = cover
                .max(tip / (top * 1440.))
                .max(0.75 * h / ((1. - top) * 1440.))
                .max((sw - x) / ((1. - left) * 2560.));
            (x - left * 2560. * scale, tip - top * 1440. * scale, scale)
        } else {
            ((sw - 2560. * cover) * 0.5, (h - 1440. * cover) * 0.7, cover)
        };
        let u = (0.04 * w - x - pan) / (2560. * scale);
        let v = -y / (1440. * scale);
        [u, v, u + w / (2560. * scale), v + h / (1440. * scale)]
    }
    pub(crate) fn rows(self, p: Picture) -> [Instance; 5] {
        let [w, h] = p.extent.map(|n| n.max(1) as f32);
        let t = if p.reduced_motion { 0. } else { p.seconds };
        let intro = |delay: f32, duration: f32| {
            if p.reduced_motion {
                1.
            } else {
                ease((t - delay) / duration, [0.2, 0.8, 0.2, 1.])
            }
        };
        let pan = if p.reduced_motion {
            0.
        } else {
            0.0216 * w * (1. - 2. * alternate(t, 36.))
        };
        let sky = Instance {
            rect: [-1., 1., 1., -1.],
            uv: self.sky_rect(w, h, pan),
            color: [w, h, t, 0.4 * (1. - intro(0., 0.7))],
            mode: 0,
            slope: 0.,
            shear: 0.,
            pad: 0,
        };
        let mut rows = [sky; 5];
        let weather = match p.weather {
            Kind::Clear => 0,
            Kind::Cloudy => 1,
            Kind::Rain => 2,
            Kind::Storm => 3,
            Kind::Mist => 4,
            Kind::Snow => 5,
        };
        let season = match p.season {
            Name::Spring => 0,
            Name::Summer => 1,
            Name::Autumn => 2,
            Name::Winter => 3,
        };
        rows[0].mode = 16 + (p.light as u32) + 4 * season + 16 * weather;
        let upright = w / h < 0.8;
        let pair = w / h <= 1.5 || h <= 500.;
        let height = if upright {
            0.28 * h
        } else {
            (0.66 * h).min(if pair { 0.588 * w } else { 0.84 * h })
        };
        let mut right = if upright { 1.06 * w } else { 0.98 * w };
        // DOM order determines layout. The centre has z-index 1.
        for i in (0..3).rev() {
            let slot = [1, 3, 2][i];
            let (iw, ih) = CAST[self.faces[i]].size;
            let fh = height * [0.84, 1., 0.9][i];
            let fw = fh * iw as f32 / ih as f32;
            let breath = if p.reduced_motion {
                0.
            } else {
                alternate(t + [2., 5., 1.][i], [7., 8.5, 6.2][i])
            };
            let rise = 0.24 * (1. - intro([0.3, 0.45, 0.6][i], 0.9));
            let bottom = (0.91 + rise - 0.012 * breath) * h;
            let r = &mut rows[slot];
            if (i == 0 && pair) || (i == 2 && upright) {
                r.rect = [0.; 4];
                continue;
            }
            r.mode = 1;
            r.rect = [
                2. * (right - fw) / w - 1.,
                1. - 2. * (bottom - fh) / h,
                2. * right / w - 1.,
                1. - 2. * bottom / h,
            ];
            let x = i as f32 * 600.;
            r.uv = slot_uv(x, 0., [iw, ih].map(|n| n as f32));
            r.color = [
                fw,
                fh,
                h,
                if p.reduced_motion {
                    1.
                } else {
                    ease(t / 0.4, [0.25, 0.1, 0.25, 1.])
                },
            ];
            right -= fw - 0.04 * h;
        }
        rows[4].mode = 2;
        rows[4].color = [w, h, 0.4 * (1. - intro(0.1, 0.7)), 1.2 * intro(0.35, 0.8)];
        rows
    }
}

use crate::{
    portraits::Output,
    portraits_gpu::{self, Drawn},
};
use sop_world::streaming::{TemporaryCpu, TemporaryGpu};
use std::sync::{
    Arc,
    atomic::{AtomicBool, Ordering},
};
const SHADER: &str = include_str!("../../../shaders/start_poster.wgsl");
const TEXTURES: usize = 4 * (2560 * 1440 + (ATLAS.0 * ATLAS.1) as usize);
pub(crate) const RESIDENT: usize = TEXTURES + crate::portraits::INSTANCE_BYTES as usize;
const STAGING: usize = 2 * 1024 * 1024;
pub const GPU_BYTES: usize = RESIDENT + STAGING;
// Includes bounded encoded files, the largest sequential decoder and all
// decoded pictures. Refunded after the last stripe reaches the queue.
pub const WORKER_BYTES: usize = 56 * 1024 * 1024;
pub const CPU_BYTES: usize =
    std::mem::size_of::<Bank>() + crate::mission_portraits_gpu::CPU_BYTES + 2048;

struct Loan {
    _cpu: TemporaryCpu,
    _gpu: TemporaryGpu,
}
pub(crate) struct Bank {
    inner: portraits_gpu::Gpu,
    source: Option<(Sheet, TemporaryCpu)>,
    pick: Pick,
    image: usize,
    line: u32,
    ready: Arc<AtomicBool>,
    last: Option<([Instance; 5],Look)>,
    motion: Motion,
    /// When the camera cards came up.
    cards: Option<f32>,
    queue: wgpu::Queue,
    loan: Arc<Loan>,
}
impl Drop for Bank {
    fn drop(&mut self) {
        let loan = self.loan.clone();
        self.queue.on_submitted_work_done(move || drop(loan));
    }
}
impl Bank {
    pub(crate) fn entrance(&self)->[f32;3]{[self.motion.title[0],self.motion.title[1],self.motion.controls]}
    pub(crate) fn draw(
        &self,
        pass: &mut wgpu::RenderPass<'_>,
        format: wgpu::TextureFormat,
        output: Output,
    ) -> Option<Drawn> {
        self.inner.draw(pass, format, output)
    }
    pub(crate) fn submitted(&self, drawn: Drawn) {
        self.inner.submitted(drawn);
    }

    fn flush(&self) {
        let ready = self.ready.clone();
        ready.store(false, Ordering::Release);
        self.queue.submit([]);
        self.queue
            .on_submitted_work_done(move || ready.store(true, Ordering::Release));
    }
    #[cfg(not(target_arch="wasm32"))]
    pub(crate) fn loading_picture(&mut self, picture: Picture) -> bool {
        // Cold stage snapshots start at the age of the loading page.
        // Continue the same motion clock on the interactive menu.
        self.motion.start.get_or_insert(0.);
        self.update(Some(picture), Side::People);
        self.inner.status().quads != 0
    }

    fn update(&mut self, picture: Option<Picture>, side: Side) {
        if picture.is_none() {
            self.inner.hide();
        }
        if !self.ready.load(Ordering::Acquire) {
            return;
        }
        if let Some((sheet, _)) = &self.source {
            let level = &sheet.levels[self.image];
            let stride = level.width as usize * 4;
            let lines =
                (level.height - self.line).min((STAGING / (stride.next_multiple_of(256))) as u32);
            let start = stride * self.line as usize;
            let slot = self.image.saturating_sub(1) as u32;
            let (x, y) = (slot % 3 * 600, slot / 3 * 1000);
            portraits_gpu::write(
                &self.queue,
                self.inner.poster_texture(self.image == 0),
                0,
                (x, y + self.line),
                level.width,
                lines,
                &level.pixels[start..start + stride * lines as usize],
            );
            self.inner.note_poster_upload(stride * lines as usize);
            self.line += lines;
            if self.line == level.height {
                self.line = 0;
                self.image += 1;
                if self.image == FILES {
                    self.source = None;
                }
            }
            self.flush();
            return;
        }
        let Some(picture) = picture else { return };
        let mut rows = self.motion.frame(self.pick, picture);
        // Keep the Prague skyline, weather and printed red footer. The
        // timetable or the cards take the place of the people.
        if !matches!(side, Side::Cameras(_)) {
            self.cards = None;
        }
        match side {
            Side::People => {}
            Side::Timetable => {
                if picture.extent[0] as f32 > 0.8 * picture.extent[1] as f32 {
                    for portrait in &mut rows[1..4] {
                        portrait.rect = [0.; 4];
                    }
                }
            }
            Side::Cameras(chosen) => {
                let from = *self.cards.get_or_insert(picture.seconds);
                let entrance = if picture.reduced_motion { 1. } else { (picture.seconds - from) / 0.45 };
                if let Some(cards) = camera_rows(picture.extent, chosen, entrance.min(1.)) {
                    // The people stand behind the footer, the cards in front.
                    rows[1] = rows[4];
                    rows[2..].copy_from_slice(&cards);
                }
            }
        }
        let frame=(rows,self.motion.shown);
        if self.last.as_ref() == Some(&frame) {
            self.inner.show();
            return;
        }
        self.inner.poster_rows(&self.queue, &rows,self.motion.shown);
        self.last = Some(frame);
        self.flush();
    }
}

impl crate::Renderer {
    #[cfg(not(target_arch="wasm32"))]
    pub fn start_poster_funded<T>(&self, cache: &sop_world::streaming::Cache<T>) -> bool {
        self.start_poster.as_ref().is_some_and(|b| {
            cache.owns_temporary_cpu(&b.loan._cpu) && cache.owns_temporary_gpu(&b.loan._gpu)
        })
    }
    // Only on the cold device worker. Each stripe is bounded and acknowledged
    // before reusing its staging credit. No waits in the window event loop.
    #[cfg(not(target_arch="wasm32"))]
    pub async fn upload_loading_poster(&mut self) -> Result<()> {
        for _ in 0..24 {
            let Some(bank) = self.start_poster.as_mut() else {
                return Ok(());
            };
            if bank.source.is_none() {
                return Ok(());
            }
            bank.update(None, Side::People);
            self.wait_source_preparation().await?;
        }
        ensure!(
            self.start_poster
                .as_ref()
                .is_none_or(|b| b.source.is_none()),
            "cold poster upload did not finish"
        );
        Ok(())
    }
    pub fn install_start_poster(
        &mut self,
        sheet: Sheet,
        worker: TemporaryCpu,
        cpu: TemporaryCpu,
        gpu: TemporaryGpu,
    ) -> Result<()> {
        ensure!(
            self.start_poster.is_none()
                && worker.same_cache_as(&cpu)
                && worker.bytes() >= WORKER_BYTES
                && cpu.bytes() >= CPU_BYTES
                && gpu.bytes() >= GPU_BYTES,
            "launch poster funding"
        );
        let inner = portraits_gpu::Gpu::with_shader(
            &self.device,
            self.format,
            (2560, 1440),
            ATLAS,
            RESIDENT as u64,
            Some(SHADER),
        )?;
        ensure!(
            inner.cpu_bytes() <= crate::mission_portraits_gpu::CPU_BYTES,
            "launch poster pipeline capacity"
        );
        self.start_poster = Some(Box::new(Bank {
            inner,
            pick: sheet.pick,
            source: Some((sheet, worker)),
            image: 0,
            line: 0,
            ready: Arc::new(AtomicBool::new(true)),
            last: None,
            motion: Motion::default(),
            cards: None,
            queue: self.queue.clone(),
            loan: Arc::new(Loan {
                _cpu: cpu,
                _gpu: gpu,
            }),
        }));
        Ok(())
    }
    pub fn start_poster_status(&self) -> Option<crate::portraits::Status> {
        self.start_poster.as_ref().map(|b| b.inner.status())
    }
    pub fn update_start_poster(&mut self, picture: Option<Picture>, side: Side) {
        if let Some(bank) = &mut self.start_poster {
            bank.update(picture, side);
        }
    }
    pub fn release_start_poster(&mut self) {
        self.start_poster = None;
    }
}
