//! Source car environment atlas, CPU side (portable: no device, no clock).
//!
//! - `src/reflections.ts`: `KINDS`, `kindAt`, `setCentre`, `STRIPS_ON`
//!   (`wantStrips(look) && loaded`).
//! - `src/main.ts`: the centre is the Old Town Square, and a car is on the
//!   riverbank when `world.waterAt` is true at any of the `NEAR_WATER` points.
//! - `src/car.ts`: `CarPool.areaOf` (looked up again only once the car has
//!   moved 25 m), `paint.w += AREA_STEP * area`, and the `CAR_GLOSS`,
//!   `CAR_REFLECT`, `CAR_STRIPS` and `CAR_STREET` constants the shader uses.
//! - `src/districts.ts`: `insideDistrict`, `Districts.at`.
use anyhow::{Result, ensure};
#[path = "titles.rs"]
pub mod titles;

/// Strips of `public/reflections.webp`, top to bottom (`KINDS`).
pub const KINDS: [&str; 7] = [
    "oldtown",
    "tenements",
    "estate",
    "villas",
    "river",
    "park",
    "country",
];
pub const OLDTOWN: u8 = 0;
pub const TENEMENTS: u8 = 1;
pub const VILLAS: u8 = 3;
pub const RIVER: u8 = 4;
pub const COUNTRY: u8 = 6;
/// car.ts: a car's kind of area rides in `paint.w` above its lamps.
pub const AREA_STEP: u32 = 256;
/// car.ts: the dents start here, so at most 8 kinds fit.
pub const DENT_STEP: u32 = 2048;
const _: () = assert!(KINDS.len() as u32 * AREA_STEP <= DENT_STEP);
/// reflections.ts `CITY_KM`.
pub const CITY_KM: f64 = 8.;
/// main.ts `setCentre`: the Old Town Square, longitude and latitude.
pub const OLD_TOWN_SQUARE: [f64; 2] = [14.4206, 50.0873];
/// main.ts `NEAR_WATER`: open water within some 40 m.
pub const NEAR_WATER: [[f64; 2]; 5] = [[0., 0.], [40., 0.], [-40., 0.], [0., 40.], [0., -40.]];
/// car.ts `areaOf`: the kind is kept until |dx| + |dy| reaches this.
pub const REUSE: f64 = 25.;

// reflections.ts BY_DISTRICT, in Source order (a later list would win).
const BY_DISTRICT: [(u8, &str); 4] = [
    (
        OLDTOWN,
        "Staré Město, Malá Strana, Hradčany, Josefov, Nové Město, Vyšehrad",
    ),
    (
        TENEMENTS,
        "Vinohrady, Žižkov, Karlín, Holešovice, Smíchov, Vršovice, Nusle, Libeň, Bubeneč, Dejvice, Vysočany, Břevnov, Košíře, Michle, Podolí, Strašnice, Bubny",
    ),
    (
        2,
        "Chodov, Háje, Stodůlky, Modřany, Bohnice, Černý Most, Prosek, Kobylisy, Řepy, Letňany, Krč, Lhotka, Petrovice, Hloubětín, Střížkov, Kamýk, Libuš, Záběhlice, Hostivař, Jinonice, Zličín, Hlubočepy, Malešice, Kyje",
    ),
    (
        VILLAS,
        "Střešovice, Hodkovičky, Braník, Troja, Liboc, Veleslavín, Vokovice, Sedlec, Suchdol, Lysolaje, Ruzyně, Motol, Radlice",
    ),
];

/// `BY_DISTRICT[name]`.
pub fn district_kind(name: &str) -> Option<u8> {
    let mut kind = None;
    for (k, names) in BY_DISTRICT {
        if names.split(',').any(|n| n.trim() == name) {
            kind = Some(k);
        }
    }
    kind
}

/// reflections.ts `kindAt(x, y, district, water)`. `district` is the name of
/// the cadastral area there; an empty name is falsy in Source, so it counts
/// as none.
pub fn kind_at(x: f64, y: f64, district: Option<&str>, water: bool, centre: [f64; 2]) -> u8 {
    if water {
        return RIVER;
    }
    let district = district.filter(|d| !d.is_empty());
    if let Some(k) = district.and_then(district_kind) {
        return k;
    }
    let km = (x - centre[0]).hypot(y - centre[1]) / 1000.;
    if district.is_some() && km < CITY_KM {
        VILLAS
    } else {
        COUNTRY
    }
}

/// One `districts.json` row (`name`, `box`, `rings`).
pub struct District {
    pub name: String,
    pub bounds: [f64; 4],
    pub rings: Vec<Vec<f64>>,
}
/// The cadastral areas, in file order. Hosts decode the JSON themselves.
#[derive(Default)]
pub struct Districts {
    list: Vec<District>,
    current: Option<usize>,
    bytes: usize,
}
pub const MAX_DISTRICTS: usize = 1024;
pub const MAX_DISTRICT_POINTS: usize = 100_000;
pub const MAX_DISTRICT_BYTES: usize = 4 * 1024 * 1024;
impl Districts {
    pub fn new(list: Vec<District>) -> Result<Self> {
        ensure!(list.len() <= MAX_DISTRICTS, "Source district rows");
        let mut points = 0;
        let mut bytes = list.capacity() * size_of::<District>();
        for d in &list {
            ensure!(
                d.name.len() <= 160 && d.bounds.iter().all(|v| v.is_finite()),
                "Source district header"
            );
            bytes += d.name.capacity() + d.rings.capacity() * size_of::<Vec<f64>>();
            for r in &d.rings {
                ensure!(
                    r.len() >= 6 && r.len().is_multiple_of(2) && r.iter().all(|v| v.is_finite()),
                    "Source district ring"
                );
                points += r.len() / 2;
                bytes += r.capacity() * 8;
            }
        }
        ensure!(
            points <= MAX_DISTRICT_POINTS && bytes <= MAX_DISTRICT_BYTES,
            "Source district envelope"
        );
        Ok(Self { list, bytes, current: None })
    }
    pub fn len(&self) -> usize {
        self.list.len()
    }
    pub fn is_empty(&self) -> bool {
        self.list.is_empty()
    }
    pub fn retained_bytes(&self) -> usize {
        size_of::<Self>() + self.bytes
    }
    fn find(&self, x: f64, y: f64) -> Option<usize> {
        self.current.filter(|&i| inside(&self.list[i],x,y)).or_else(||
            self.list.iter().enumerate().position(|(i,d)| Some(i)!=self.current && inside(d,x,y))
        )
    }
    pub fn at(&self, x: f64, y: f64) -> Option<&str> {
        self.find(x,y).map(|i| self.list[i].name.as_str())
    }
}
/// districts.ts `insideDistrict` (even-odd over every ring).
pub fn inside(d: &District, x: f64, y: f64) -> bool {
    let [x0, y0, x1, y1] = d.bounds;
    if x < x0 || x > x1 || y < y0 || y > y1 {
        return false;
    }
    let mut odd = false;
    for r in &d.rings {
        let mut j = r.len() - 2;
        for i in (0..r.len()).step_by(2) {
            let (yi, yj) = (r[i + 1], r[j + 1]);
            if (yi > y) != (yj > y) && x < r[j] + (y - yj) / (yi - yj) * (r[i] - r[j]) {
                odd = !odd;
            }
            j = i;
        }
    }
    odd
}

/// car.ts `CarPool.areas`: per body, where its kind was last looked up.
#[derive(Clone, Copy, Debug)]
struct Entry {
    key: u64,
    at: [f64; 2],
    kind: u8,
    seen: u64,
}
// 2,048 rows of 40 B: the documented 81,920 B.
const _: () = assert!(size_of::<Entry>() == 40);
pub struct AreaCache {
    entries: Vec<Entry>,
    // Consecutive slots within a parked cohort usually arrive in ID order.
    // Always check the full generation and slot, even within one picture.
    next: usize,
    limit:usize,
    frame: u64,
    looked_up: usize,
    reused: usize,
}
/// Retained capacity: every city identity (1024) plus the Original Hatch,
/// with headroom so a recycled identity never evicts a live one.
pub const AREA_CAPACITY: usize = 2048;
#[derive(Clone, Copy, Debug, Default, serde::Serialize)]
pub struct AreaStats {
    pub bodies: usize,
    pub looked_up: usize,
    pub reused: usize,
    /// Bodies asked for this picture, by kind (KINDS order).
    pub kinds: [usize; 7],
}
impl AreaCache {
    /// No allocation before a host can fund the real Source cache.
    pub fn deferred()->Self{Self{entries:Vec::new(),next:0,limit:0,frame:0,looked_up:0,reused:0}}
    pub fn new() -> Result<Self> {
        let mut entries = Vec::new();
        entries.try_reserve_exact(AREA_CAPACITY)?;
        Ok(Self {
            entries,
            next: 0,
            limit:AREA_CAPACITY,
            frame: 0,
            looked_up: 0,
            reused: 0,
        })
    }
    /// Caller pays the complete old/new CPU vector before this cold growth.
    /// GPU instance/atlas capacities are unrelated and remain unchanged.
    pub const fn capacity_bytes(entries:usize)->usize{size_of::<Self>()+entries*size_of::<Entry>()}
    pub fn capacity(&self)->usize{self.limit}
    pub fn reserve_capacity(&mut self,required:usize)->Result<()>{
        if required<=self.limit{return Ok(());}
        let mut entries=Vec::new();entries.try_reserve_exact(required)?;
        ensure!(entries.capacity()==required,"actual car area census allocation");
        entries.extend_from_slice(&self.entries);let old=std::mem::replace(&mut self.entries,entries);drop(old);self.limit=required;Ok(())
    }
    pub fn retained_bytes(&self) -> usize {
        size_of::<Self>() + self.entries.capacity() * size_of::<Entry>()
    }
    /// One picture's lookups start here (counts reset; nothing is dropped).
    pub fn reset_scene(&mut self){self.entries.clear();self.next=0;self.frame=0;self.looked_up=0;self.reused=0;}
    pub fn begin(&mut self) {
        self.next = 0;
        self.frame += 1;
        self.looked_up = 0;
        self.reused = 0;
    }
    pub fn stats(&self) -> AreaStats {
        let mut kinds = [0; 7];
        for e in self.entries.iter().filter(|e| e.seen == self.frame) {
            kinds[e.kind as usize] += 1;
        }
        AreaStats {
            bodies: self.entries.len(),
            looked_up: self.looked_up,
            reused: self.reused,
            kinds,
        }
    }
    /// The kind kept for `key`, if it has one.
    pub fn kind_of(&self, key: u64) -> Option<u8> {
        self.entries
            .binary_search_by_key(&key, |e| e.key)
            .ok()
            .map(|n| self.entries[n].kind)
    }
    /// `areaOf(c)`: the kept kind while the body is within 25 m (Manhattan)
    /// of where it was looked up, else `look(x, y)` and keep that.
    pub fn area(&mut self, key: u64, x: f64, y: f64, look: impl FnOnce(f64, f64) -> u8) -> Result<u8> {
        ensure!(self.limit>0&&self.entries.capacity()>=self.limit,"Source car area cache not funded");
        ensure!(x.is_finite() && y.is_finite(), "car area position");
        let frame = self.frame;
        let slot = if self.entries.get(self.next).is_some_and(|e| e.key == key) {
            Ok(self.next)
        } else {
            self.entries.binary_search_by_key(&key, |e| e.key)
        };
        match slot {
            Ok(n) => {
                self.next = n + 1;
                let e = &mut self.entries[n];
                e.seen = frame;
                if (x - e.at[0]).abs() + (y - e.at[1]).abs() < REUSE {
                    self.reused += 1;
                    return Ok(e.kind);
                }
                let kind = look(x, y);
                ensure!((kind as usize) < KINDS.len(), "car area kind");
                *e = Entry { key, at: [x, y], kind, seen: frame };
                self.looked_up += 1;
                Ok(kind)
            }
            Err(mut n) => {
                let kind = look(x, y);
                ensure!((kind as usize) < KINDS.len(), "car area kind");
                if self.entries.len() == self.limit {
                    // The body seen longest ago leaves (never one of this picture's).
                    let (old, e) = self
                        .entries
                        .iter()
                        .enumerate()
                        .min_by_key(|(_, e)| e.seen)
                        .map(|(i, e)| (i, *e))
                        .unwrap();
                    ensure!(e.seen != frame, "car area capacity within one picture");
                    self.entries.remove(old);
                    if old < n {
                        n -= 1;
                    }
                }
                self.entries.insert(n, Entry { key, at: [x, y], kind, seen: frame });
                self.next = n + 1;
                self.looked_up += 1;
                Ok(kind)
            }
        }
    }
}

/// Lamp flags (< 256) plus `AREA_STEP` x a kind: what `paint.w` may hold.
pub const PACKED_LIMIT: u32 = AREA_STEP * KINDS.len() as u32;
/// `lamps + AREA_STEP * area`, as car.ts packs `paint.w` (the dents have
/// their own bank natively, so nothing sits above).
pub fn pack_area(lamps: u32, area: u8) -> Result<u32> {
    ensure!(
        lamps < AREA_STEP && (area as usize) < KINDS.len(),
        "car lamps/area packing"
    );
    Ok(lamps + AREA_STEP * u32::from(area))
}
pub fn unpack_area(packed: u32) -> (u32, u8) {
    (packed % AREA_STEP, ((packed / AREA_STEP) % (DENT_STEP / AREA_STEP)) as u8)
}

/// What shiny surfaces mirror; shared with the other lit families.
pub const STREET_MIRROR: &str = include_str!("../../../../shaders/street_mirror.wgsl");

/// The vehicles' finish, as the shader takes it.
pub mod constants {
    /// Lacquer seen straight on: 4 % and a little for polish.
    pub const LACQUER: f32 = 0.045;
    pub const PANE: f32 = 0.14;
    /// The most any grazing panel returns.
    pub const GRAZE: f32 = 0.75;
    /// Mip levels of softness at street level, as car.ts has it: a sharp street on
    /// every panel makes smooth coachwork look crumpled.
    pub const SOFT: f32 = 3.;
    pub const FLAKES: f32 = 0.75;
    pub const WET: f32 = 1.35;
    pub const DARKER: f32 = 0.85;
    /// Street lamps in the coat.
    pub const DRY: f32 = 0.25;
    pub const LAMPS: f32 = 0.12;
    pub const RIM: [f32; 2] = [0.5, 0.8];
    pub const RIM_LAMPS: f32 = 0.3;
    pub const GLASS: f32 = 2.5;
    pub const EDGE: f32 = 0.17;
    pub const RAGGED: f32 = 0.09;
    /// The sun again in the mirrored street; shadows can't reach it, so keep it faint.
    pub const GLINT: f32 = 0.08;
    /// Sun in the lacquer, from above and at street level: a flat roof seen from
    /// above would otherwise carry a white patch half its size.
    pub const SUN: [f32; 2] = [0.004, 0.018];
    pub const SUN_SHARP: f32 = 1200.;
    /// Share left of the street's picture looking straight down on a panel at
    /// street level, so a blue sky doesn't turn red paint magenta.
    pub const SQUARE: f32 = 0.4;
    pub const SHEEN: f32 = 0.35;
    pub const SHEEN_SHARP: f32 = 22.;
    pub const SHARP: f32 = 900.;
    pub const STRIP_TOP: f32 = 0.7;
    pub const ACROSS: f32 = 0.55;
    pub const STRIP_HORIZON: f32 = 0.806;
}

/// What the car materials hear each picture.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct EnvironmentFrame {
    /// graphics.ts `wantStrips(look)`: every tier but Lowest.
    pub strips_wanted: bool,
    /// car.ts `CAR_STREET` (CarPool.render's `streetView`).
    pub street_view: bool,
    /// weather `uWet`, `uSnow` (0..1).
    pub wet: f32,
    pub snow: f32,
}
#[repr(C)]
#[derive(Clone, Copy, Debug, Default, PartialEq, bytemuck::Pod, bytemuck::Zeroable)]
pub struct EnvironmentUniform {
    /// strips on (wanted and loaded), street view, wet, snow.
    pub control: [f32; 4],
}
pub const UNIFORM_BYTES: u64 = size_of::<EnvironmentUniform>() as u64;
const _: () = assert!(UNIFORM_BYTES == 16);
impl EnvironmentFrame {
    /// `STRIPS_ON = wanted && loaded`.
    pub fn uniform(&self, strips_loaded: bool) -> Result<EnvironmentUniform> {
        ensure!(
            [self.wet, self.snow]
                .iter()
                .all(|v| v.is_finite() && (0. ..=1.).contains(v)),
            "car environment weather"
        );
        Ok(EnvironmentUniform {
            control: [
                f32::from(u8::from(self.strips_wanted && strips_loaded)),
                f32::from(u8::from(self.street_view)),
                self.wet,
                self.snow,
            ],
        })
    }
}

/// The shader side (car.ts VEHICLE_VIEW_GLSL/COAT_GLSL, webgpu/vehicles.ts
/// `carStreet`/`carCoat`), at group 2 bindings 8, 9 and 10 of every car
/// family. It reads the shared light as `light` (sky_ref, street_ref, sun,
/// radiance). On Ultra Source also blends its probe cube in; Native renders
/// High, where `uProbeAt.w` is 0 and that term is nothing.
pub fn wgsl() -> String {
    use constants::*;
    format!(
        r#"
struct CarEnvironment {{control:vec4<f32>}};
@group(2) @binding(8) var<uniform> car_environment:CarEnvironment;
@group(2) @binding(9) var car_strips:texture_2d<f32>;
@group(2) @binding(10) var car_strips_sampler:sampler;
fn car_luma(c:vec3<f32>)->f32{{return dot(c,vec3(.3,.59,.11));}}
// Set by source_car_wear, which knows the mesh's own colour.
fn car_glazed()->bool{{return car_pane;}}
{MIRROR}
// Snow on what faces up, and wet paint a little darker (webgpu/vehicles.ts).
fn car_weather(c:vec3<f32>,n:vec3<f32>)->vec3<f32>{{
 let cover=smoothstep(.75,.95,n.y)*smoothstep(.1,.6,car_environment.control.w)*.6;
 return mix(c,vec3(.8,.82,.86),cover)*mix(1.,{DARKER:?},car_environment.control.z*smoothstep(.35,.9,n.y));
}}
// The street round the car in the world direction r, in the car's kind of
// area; `soft` mip levels down for paint that isn't a mirror.
fn car_street_soft(r:vec3<f32>,area:f32,soft:f32)->vec3<f32>{{
 let a=atan2(r.z,r.x);
 let edge={EDGE:?}+{RAGGED:?}*(.55*sin(a*5.)+.3*sin(a*13.+1.7)+.15*sin(a*31.+.4));
 let sky=mirror_sky(r);let lit=mirror_wall(r);let ground=mirror_ground(r);
 let above=smoothstep(-.06,0.,r.y);
 let made=mix(ground,mix(lit*.42,sky,smoothstep(edge-.015,edge+.015,r.y)),above);
 // Doors look slightly down, across the road to parked cars and doorways rather
 // than on to bare ground for ever: stretch that band and let openings break it.
 let slope=r.y/max(length(r.xz),.001);let below=smoothstep(.02,-.06,slope);
 let v={STRIP_HORIZON:?}*(1.-slope*mix(1.,{ACROSS:?},below)/{STRIP_TOP:?});
 let openings=mix(1.,.30+.55*smoothstep(-.35,.25,sin(a*19.)+.6*sin(a*43.+1.3)),below*smoothstep(-.34,-.24,slope));
 // The angle wraps behind the car: take the short way round, or a coarse mip draws a line there.
 let at=vec2(a/6.2832+.5,1.-(area+clamp(v,.01,.99))/{kinds:?});let wide=exp2(soft);
 let dx=dpdx(at);let dy=dpdy(at);
 let s=textureSampleGrad(car_strips,car_strips_sampler,at,vec2(dx.x-round(dx.x),dx.y)*wide,vec2(dy.x-round(dy.x),dy.y)*wide);
 let strip=select(mix(mix(ground,sky,above),s.rgb*lit*openings,s.a*step(0.,v)),ground,v>1.);
 let c=select(made,strip,car_environment.control.x>.5);
 return c+light.radiance.rgb*pow(max(dot(r,light.sun.xyz),0.),{SHARP:?})*{GLINT:?};
}}
// The sun in the lacquer: a small hard glint, and round it the broad sheen of
// metallic flakes in the paint's own colour. `sun` is what shadow and cloud leave.
fn car_highlight(c:vec3<f32>,n:vec3<f32>,v:vec3<f32>,coat:f32,sun:f32)->vec3<f32>{{
 let glint=base_phong_specular(n,v,light.sun.xyz,light.radiance.xyz,vec3(mix({SUN0:?},{SUN1:?},car_environment.control.y)*coat),{SUN_SHARP:?},sun);
 return glint+base_phong_specular(n,v,light.sun.xyz,light.radiance.xyz,c*({SHEEN:?}*car_metal(c)*coat),{SHEEN_SHARP:?},sun);
}}
// Greys, silvers and blues are metallic; white, black and strong reds are solid.
fn car_metal(c:vec3<f32>)->f32{{
 let high=max(c.r,max(c.g,c.b));let chroma=(high-min(c.r,min(c.g,c.b)))/max(high,.001);
 return select(smoothstep(.02,.06,high)*(1.-smoothstep(.45,.62,high))*(1.-smoothstep(.55,.8,chroma)),0.,car_glazed())*(1.-car_soil);
}}
// Clear coat or glass: c the paint, n the shading normal, v towards the eye (world).
fn car_coat(c:vec3<f32>,n:vec3<f32>,v:vec3<f32>,lamp:vec3<f32>,area:f32)->vec3<f32>{{
 let wet=car_environment.control.z;
 let glazed=car_glazed();let nv=clamp(dot(n,v),0.,1.);
 // Lacquer returns 4 %; a pane has two faces, and the blend takes part of it back.
 let reflect_share=mirror_fresnel(nv,select({LACQUER:?},{PANE:?},glazed));
 let share=min(reflect_share,{GRAZE:?})*(1.-.8*car_soil)*mix(1.,{WET:?},wet*(1.-reflect_share));
 let square=select(mix({SQUARE:?},1.,smoothstep(.45,.95,1.-nv)),1.,glazed);
 let mirrored=car_street_soft(reflect(-v,n),area,{SOFT:?}*car_environment.control.y)*(share*mix(1.,square,car_environment.control.y));
 // Metallic paint: flakes lie flat under the lacquer, so grey, silver and blue
 // bodies show sky above and street below in their own colour.
 let metal=car_metal(c);
 let r=reflect(-v,n);
 // Below, a street of walls and paving in skylight, not bare ground: that alone
 // would take all the blue out of a sill and leave it olive.
 let low=mix(light.ground.rgb,light.sky.rgb,.35)*.8;
 let flakes=mix(low,light.sky.rgb,smoothstep(-.25,.35,r.y))-mix(light.ground.rgb,light.sky.rgb,n.y*.5+.5);
 let slant=1.-nv;let s4=slant*slant*slant*slant;let up=smoothstep(.35,.9,n.y);
 let glass=select(1.,{GLASS:?},glazed);
 return mirrored+c*flakes*(.31831*{FLAKES:?}*metal)+lamp*({LAMPS:?}*mix({DRY:?},1.,wet)*up+{RIM_LAMPS:?}*s4*mix({RIM0:?},{RIM1:?},wet))*glass;
}}
"#,
        MIRROR = STREET_MIRROR,
        kinds = KINDS.len() as f32,
        RIM0 = RIM[0],
        RIM1 = RIM[1],
        SUN0 = SUN[0],
        SUN1 = SUN[1],
    )
}
/// Trams and the funicular have no road wear, which sets `car_pane` elsewhere.
pub fn rail_wgsl() -> String {
    format!("var<private> car_pane:bool=false;var<private> car_soil:f32=0.;\n{}", wgsl())
}
