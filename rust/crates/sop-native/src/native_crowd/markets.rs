//! MarketCustomers owns only hold intents. The normal Crowd retains actors,
//! movement, avoidance, support and interruption by threats.
use super::*;
use crowd::{Hold, State};
use sop_core::network::GraphMemory;
use sop_world::festive::Site;
type Result<T> = std::result::Result<T, NetworkError>;

#[derive(Clone, Copy)]
struct Spot {
    x: f64,
    y: f64,
    h: f64,
    taken: bool,
    from: f64,
}
struct Patron {
    id: CityActorId,
    hold: Hold,
    spot: usize,
    by: f64,
    until: f64,
}
#[derive(Default)]
struct Trade {
    spots: Vec<Spot>,
    posts: Vec<Spot>,
    customers: Vec<Patron>,
    sellers: Vec<Patron>,
    next: f64,
    open: bool,
}
pub(super) struct Markets {
    time: f64,
    trades: [Trade; 4],
    near: Vec<(f64, usize)>,
    memory: GraphMemory,
}
impl Markets {
    pub fn bytes(&self) -> usize {
        self.memory.bytes()
    }
    fn new(graph: &WalkGraph) -> Result<Box<Self>> {
        let memory = graph.budget().reserve_memory(
            size_of::<Self>() + 4 * 48 * (size_of::<Spot>() + size_of::<Patron>()),
        )?;
        let mut m = Box::new(Self {
            time: 0.,
            trades: Default::default(),
            near: Vec::new(),
            memory,
        });
        for t in &mut m.trades {
            for (list, count) in [(&mut t.spots, 36), (&mut t.posts, 12)] {
                list.try_reserve_exact(count)
                    .map_err(|_| NetworkError::Limit("market counters"))?;
            }
            for (list, count) in [(&mut t.customers, 36), (&mut t.sellers, 12)] {
                list.try_reserve_exact(count)
                    .map_err(|_| NetworkError::Limit("market holds"))?;
            }
        }
        Ok(m)
    }
}
struct Frame<'a> {
    crowd: &'a mut Crowd,
    tours: Option<&'a crowd::tours::Tours>,
    env: &'a dyn Environment,
    graph: &'a WalkGraph,
    random: &'a mut dyn FnMut() -> f64,
    hidden: &'a mut dyn FnMut(f64, f64) -> bool,
    now: f64,
    near: &'a mut Vec<(f64, usize)>,
}
impl Frame<'_> {
    fn blocked(&self, x: f64, y: f64) -> Result<bool> {
        Ok(self.env.cell(x, y)? != 0 || self.env.fence(x, y, 0.15, 0.)?)
    }
    fn free(&self, o: &crowd::Civilian) -> bool {
        let p = o.person();
        p.state == State::Walk
            && !p.kept
            && p.hurt.is_none()
            && !self.tours.is_some_and(|t| t.has_route(o.id(), p.serial))
    }
    fn pick(&mut self, spot: Spot, seller: bool) -> Result<Option<(CityActorId, bool, f64)>> {
        let hidden = seller || (self.hidden)(spot.x, spot.y);
        let people = self.crowd.people();
        if hidden {
            for k in 0..if seller { 80 } else { 40 } {
                let i = ((self.random)() * people.len() as f64).floor() as usize;
                if let Some(o) = people.get(i)
                    && self.free(o)
                    && (k >= 40 || (self.hidden)(o.person().x, o.person().y))
                {
                    return Ok(Some((o.id(), true, 0.)));
                }
            }
        } else {
            self.near.clear();
            for (i, o) in people.iter().enumerate() {
                if self.free(o) {
                    let d = (o.person().x - spot.x).hypot(o.person().y - spot.y);
                    if d < 40. {
                        self.near.push((d, i));
                    }
                }
            }
            self.near
                .sort_unstable_by(|a, b| a.0.total_cmp(&b.0).then(a.1.cmp(&b.1)));
            'next: for &(d, i) in self.near.iter() {
                let o = &people[i];
                let p = o.person();
                let n = (d / 0.4).ceil() as i32;
                for k in 1..n {
                    if self.blocked(
                        p.x + (spot.x - p.x) * f64::from(k) / f64::from(n),
                        p.y + (spot.y - p.y) * f64::from(k) / f64::from(n),
                    )? {
                        continue 'next;
                    }
                }
                return Ok(Some((o.id(), false, d / 1.1)));
            }
        }
        Ok(None)
    }
    fn bring(&mut self, spots: &mut [Spot], list: &mut Vec<Patron>, seller: bool) -> Result<bool> {
        let Some((spot, s)) = spots
            .iter_mut()
            .enumerate()
            .find(|(_, s)| !s.taken && self.now >= s.from)
        else {
            return Ok(false);
        };
        let Some((id, hidden, walk)) = self.pick(*s, seller)? else {
            return Ok(false);
        };
        let hold = Hold {
            serial: 1,
            key: self.crowd.next_hold_key()?,
            x: s.x,
            y: s.y,
            heading: s.h,
        };
        if !self.crowd.hold_person(id, hold, hidden)? {
            return Err(NetworkError::Invalid("market actor changed"));
        }
        s.taken = true;
        list.push(Patron {
            id,
            hold,
            spot,
            by: self.now + walk + 14.,
            until: if seller {
                f64::INFINITY
            } else {
                self.now + walk + 18. + (self.random)() * 52.
            },
        });
        Ok(true)
    }
    fn release(
        &mut self,
        spots: &mut [Spot],
        list: &mut Vec<Patron>,
        seller: bool,
        closing: bool,
    ) -> Result<()> {
        let mut i = 0;
        while i < list.len() {
            let c = &list[i];
            if let Some(p) = self
                .crowd
                .people()
                .iter()
                .find(|o| o.id() == c.id)
                .map(|o| o.person())
                && p.state == State::Hold
                && p.hold == Some(c.hold)
            {
                if !closing
                    && (seller
                        || self.now <= c.until
                            && (self.now <= c.by || (p.x - c.hold.x).hypot(p.y - c.hold.y) <= 0.5))
                {
                    i += 1;
                    continue;
                }
                let hidden = (self.hidden)(p.x, p.y);
                self.crowd.release_hold_key(
                    self.graph,
                    self.env,
                    c.id,
                    c.hold.key,
                    c.hold.serial,
                    hidden,
                    self.random,
                )?;
            } else if seller {
                spots[c.spot].from = self.now + 60.;
            }
            spots[c.spot].taken = false;
            list.remove(i);
        }
        Ok(())
    }
    fn layout(&mut self, t: &mut Trade, m: &Site) -> Result<()> {
        t.spots.clear();
        t.posts.clear();
        for &[east, north, facing] in &m.stalls {
            let (nx, ny) = (facing * std::f64::consts::PI / 180.).sin_cos();
            for across in [-0.9, 0., 0.9] {
                let o = 1.1 + 0.6 + (self.random)() * 0.45;
                let l = across + ((self.random)() - 0.5) * 0.35;
                let x = m.centre[0] + east + nx * o + ny * l;
                let y = m.centre[1] + north + ny * o - nx * l;
                if !self.blocked(x, y)? {
                    t.spots.push(Spot {
                        x,
                        y,
                        h: (-ny).atan2(-nx) + ((self.random)() - 0.5) * 0.5,
                        taken: false,
                        from: 0.,
                    });
                }
            }
        }
        for i in (1..t.spots.len()).rev() {
            let j = ((self.random)() * (i + 1) as f64) as usize;
            t.spots.swap(i, j);
        }
        for &[east, north, facing] in &m.stalls {
            let (nx, ny) = (facing * std::f64::consts::PI / 180.).sin_cos();
            let o = 1.1 - 0.55 - (self.random)() * 0.2;
            let l = ((self.random)() - 0.5) * 1.4;
            t.posts.push(Spot {
                x: m.centre[0] + east + nx * o + ny * l,
                y: m.centre[1] + north + ny * o - nx * l,
                h: ny.atan2(nx) + ((self.random)() - 0.5) * 0.6,
                taken: false,
                from: 0.,
            });
        }
        t.open = true;
        t.next = self.now;
        Ok(())
    }
    fn trade(&mut self, t: &mut Trade, m: &Site, share: f64) -> Result<()> {
        if share <= 0. {
            if t.open {
                self.release(&mut t.spots, &mut t.customers, false, true)?;
                self.release(&mut t.posts, &mut t.sellers, true, true)?;
                t.open = false;
            }
            return Ok(());
        }
        if !t.open {
            self.layout(t, m)?;
        }
        self.release(&mut t.posts, &mut t.sellers, true, false)?;
        let staffed = (m.stalls.len() as f64 * (share * 2.).min(1.)).round() as usize;
        while t.sellers.len() < staffed && self.bring(&mut t.posts, &mut t.sellers, true)? {}
        self.release(&mut t.spots, &mut t.customers, false, false)?;
        let want = t
            .spots
            .len()
            .min((m.stalls.len() as f64 * 1.1 * share).round() as usize);
        if t.customers.len() < want && self.now >= t.next {
            self.bring(&mut t.spots, &mut t.customers, false)?;
            t.next = self.now + 0.4 + (self.random)() * 2.5;
        }
        Ok(())
    }
}
fn opening(hour: f64, festive: f64, rain: f64, factor: f64) -> f64 {
    festive
        * (hour - 9.5).clamp(0., 1.)
        * (22. - hour).clamp(0., 1.)
        * if rain > 0.5 { 0.5 } else { 1. }
        * factor
}
impl NativeCrowd {
    #[allow(
        clippy::too_many_arguments,
        reason = "Source market phase uses the shared crowd, view, time, weather and RNG"
    )]
    pub fn update_markets(
        &mut self,
        graph: &WalkGraph,
        world: &impl Ground,
        sites: &[Site],
        centre: [f64; 2],
        radius: f64,
        dt: f64,
        time: f64,
        festive: f64,
        rain: f64,
        random: &mut dyn FnMut() -> f64,
        hidden: &mut dyn FnMut(f64, f64) -> bool,
    ) -> Result<()> {
        let Some(settings) = self.source_population_settings() else {
            return Ok(());
        };
        let share = opening(time % 86400. / 3600., festive, rain, settings.factor());
        if sites.is_empty() || (share <= 0. && self.markets.is_none()) {
            return Ok(());
        }
        if self.markets.is_none() {
            self.markets = Some(Markets::new(graph)?);
        }
        let m = self.markets.as_mut().unwrap();
        m.time += dt;
        if graph.edges().is_empty() {
            return Ok(());
        }
        let n = self.core.people().len();
        if n > m.near.capacity() {
            m.memory
                .grow_to(m.memory.bytes() + (n - m.near.capacity()) * size_of::<(f64, usize)>())?;
            m.near.clear();
            m.near
                .try_reserve_exact(n)
                .map_err(|_| NetworkError::Limit("market customer selection"))?;
        }
        let mut f = Frame {
            crowd: &mut self.core,
            tours: self.tours.as_deref(),
            env: &NativeEnvironment {
                ground: world,
                traffic: None,
                velocities: None,
                foreground: None,
            },
            graph,
            random,
            hidden,
            now: m.time,
            near: &mut m.near,
        };
        for site in sites {
            let near =
                (site.centre[0] - centre[0]).hypot(site.centre[1] - centre[1]) < radius + 60.;
            f.trade(
                &mut m.trades[site.index],
                site,
                if near { share } else { 0. },
            )?;
        }
        Ok(())
    }
}
#[cfg(test)]
mod tests {
    #[test]
    fn market_hours_and_rain() {
        assert_eq!(super::opening(9.5, 1., 0., 1.), 0.);
        assert_eq!(super::opening(10., 1., 0.5, 1.), 0.5);
        assert_eq!(super::opening(21.5, 1., 0.6, 0.5), 0.125);
        assert_eq!(super::opening(22., 1., 0., 1.), 0.);
    }
}
