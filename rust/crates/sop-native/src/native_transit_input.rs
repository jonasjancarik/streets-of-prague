//! Source uses held Space to wait, independently of vehicle brakes and jump edges.
use winit::keyboard::KeyCode;
use crate::native_departures::Page;


use crate::native_game_hud::FootPrompt;
use sop_app::persistence::preferences::Lang;

/// Board clocks are sampled independently of actual doors. Follow the
/// interaction owners without selecting a page or advancing any service.
pub(super) fn boarding_hint<'a, 'b>(
    scratch: &'a mut String,
    lang: Lang,
    pad: bool,
    board: Option<(bool, f64)>,
    foot: Option<FootPrompt>,
    bus: impl FnOnce() -> Option<(&'b str, &'b str)>,
    tram: impl FnOnce() -> Option<(&'b str, &'b str)>,
) -> Option<&'a str> {
    use crate::native_bus_hud::departure;
    let cs = lang == Lang::Cs;
    scratch.clear();
    let aircraft = matches!(foot, Some(FootPrompt::Helicopter));
    if let Some(route) = bus().or_else(|| if aircraft { None } else { tram() }) {
        departure::platform(scratch, cs, false, 1., Some(route));
    } else {
        // Away from a timetable the normal street HUD owns these prompts.
        let (is_tram, scale) = board?;
        let prompt = foot?;
        let wait = match prompt {
            FootPrompt::Metro(_) | FootPrompt::Train(_) => false,
            FootPrompt::Car | FootPrompt::Cycle | FootPrompt::Helicopter => true,
            _ => return None,
        };
        prompt.write(scratch, lang);
        if wait {
            scratch.push_str("   ");
            if scale > 1.5 {
                departure::platform(scratch, cs, is_tram, scale, None);
            } else {
                departure::wait_instruction(scratch, cs, is_tram, pad);
            }
        }
    }
    if pad {
        scratch.replace_range(..1, "X");
    }
    Some(scratch)
}

#[test]
fn live_doors_outrank_the_sampled_timetable_and_keep_names() {
    let mut buffer = String::with_capacity(256);
    let first = boarding_hint(&mut buffer, Lang::En, false, Some((true, 1.)), Some(FootPrompt::Car),
        || Some(("123", "E   X")), || panic!("a bus already owns E"));
    assert_eq!(first, Some("E GET ON THE 123 TO E   X"));
    let next = boarding_hint(&mut buffer, Lang::Cs, true, None, None, || None, || Some(("9", "Řepy")));
    assert_eq!(next, Some("X NASTOUPIT DO LINKY 9 SMĚR Řepy"));
    assert!(boarding_hint(&mut buffer, Lang::Cs, false, None, None, || None, || None).is_none());
    assert!(buffer.is_empty());
    assert_eq!(buffer.capacity(), 256);
}

#[test]
fn platform_wait_shares_real_vehicle_actions_without_promising_a_door() {
    let mut buffer = String::with_capacity(256);
    let tram = Some((true, 1.));
    let bus = Some((false, 2.5));
    for (board, foot, lang, pad, expected) in [
        (tram, FootPrompt::Car, Lang::En, false, Some("E GET IN   HOLD SPACE TO WAIT FOR A TRAM")),
        (tram, FootPrompt::Cycle, Lang::Cs, true, Some("X NASEDNOUT   PODRŽENÍM A POČKÁŠ NA TRAMVAJ")),
        (bus, FootPrompt::Car, Lang::En, true, Some("X GET IN   WAITING FOR A BUS · 3× SPEED")),
        (bus, FootPrompt::metro("Anděl"), Lang::Cs, false, Some("E METRO ANDĚL")),
        (tram, FootPrompt::TakeBag, Lang::En, false, None),
        (None, FootPrompt::Car, Lang::En, true, None),
    ] {
        assert_eq!(boarding_hint(&mut buffer, lang, pad, board, Some(foot), ||None, ||None), expected);
    }
    let heli = Some(FootPrompt::Helicopter);
    assert_eq!(boarding_hint(&mut buffer, Lang::En, true, tram, heli, ||None, ||panic!()),
        Some("X BOARD HELICOPTER   HOLD A TO WAIT FOR A TRAM"));
    assert_eq!(boarding_hint(&mut buffer, Lang::En, false, tram, heli, ||Some(("123","E")), ||panic!()),
        Some("E GET ON THE 123 TO E"));
    assert_eq!(buffer.capacity(), 256);
}

pub fn wait_held(brake: bool, space: bool, flight: bool) -> bool {
    brake || (space && !flight)
}

pub use crate::native_bus_passenger::wait_frame;

/// main.ts projects a street walker's stick before checking whether holding
/// Space can speed up the world. Read the intent without consuming camera turn.
pub fn wait_movement(game: &sop_core::play::Game, input: sop_core::driving::Controls, foot: bool) -> f64 {
    if foot && input.aim.is_some() {
        game.foot_intent(input).0.throttle
    } else {
        input.throttle
    }
}

/// main.ts StopBoard.update uses the walker's location even on a bus,
/// taxi, boat or funicular. A passenger may pass a sign without gaining
/// any right to interact with it. Keep the input gate separate.
pub(super) fn sample_board(game: &sop_core::play::Game, tram: bool, aircraft: bool) -> bool {
    !tram && !game.driving && !aircraft && game.walker.flight.is_none()
        && game.walker_support.level != Some(sop_core::support::ROOFTOP)
}

impl crate::App {
    pub(super) fn transit_on_foot(&self) -> bool {
        !self.game.driving && !self.player_air.active() && !self.tram_service.active()
            && !self.bus_service.active() && !self.taxi.riding() && !self.funicular.active()
            && !self.ferries.active() && !self.boats.active()
    }

    pub(super) fn platform_eligible(&self) -> bool {
        self.transit_on_foot() && !self.game.boarding.active()
            && self.game.walker.flight.is_none()
            && self.game.walker_support.level != Some(sop_core::support::ROOFTOP)
    }
}

/// A mixed-device release is represented as a retained press by the key
/// merger. Only an actual OS key repeat can move a passenger selection again.
pub fn repeat_stop(key: KeyCode, held_elsewhere: bool, from_pad: bool) -> bool {
    !held_elsewhere && !from_pad && stop_step(key).is_some()
}

pub fn stop_step(key: KeyCode) -> Option<i32> {
    match key {
        KeyCode::KeyW | KeyCode::ArrowUp => Some(-1),
        KeyCode::KeyS | KeyCode::ArrowDown => Some(1),
        _ => None,
    }
}

pub fn junction(metres:f64,choices:usize)->bool{
    metres<400. && choices>1
}
pub fn distance(metres:f64)->f64{
    (sop_core::money::js_round(metres/10.)*10.).max(0.)
}

use sop_core::{city_identity::CityActorId,trams::TramId};
pub const DUTY_ROW: usize = 11;
#[derive(Clone,Copy,Debug,PartialEq,Eq)]
pub enum Choices {
    Pages(usize, bool),
    Bus(CityActorId,usize,usize),
    // Include eligibility in the published snapshot. A press that crosses
    // a departure must not act on the next service or select a stop.
    Tram(TramId,[usize;6],usize,bool),
    Turn(TramId,[Option<usize>;3]),
}
#[derive(Clone,Copy,Debug,PartialEq,Eq)]
pub enum Choice { Page(Page), Bus(usize), Tram(usize), Duty, Turn(i8) }
impl Choices {
    pub fn bus(owner:&crate::native_buses::State,traffic:&crate::native_traffic::NativeTraffic)->Option<Self>{
        let range=owner.ride.upcoming(traffic.core_traffic()).ok()?;
        Some(Self::Bus(owner.ride.vehicle?,range.start,range.end))
    }
    pub fn tram(state:&crate::native_tram_main::State)->Option<Self>{
        if state.takeover.is_some() || state.takeover_requested.is_some(){return None;}
        let owner=state.owner.as_ref()?;
        let vehicle=owner.ride.vehicle?;
        let actor=owner.ride.actual(&owner.service).ok()?;
        if let Some(d)=&actor.manual {
            if !junction(d.junction,d.options.len()){return None;}
            return Some(Self::Turn(vehicle,[1,0,-1].map(|turn|d.options.iter().find(|o|o.turn==turn).map(|o|o.node))));
        }
        let (stops,count)=owner.ride.upcoming(&owner.service).ok()?;
        Some(Self::Tram(vehicle,stops,count,state.duty_available()))
    }
    pub fn board(sign:Option<usize>,rows:&[String])->Option<Self>{
        let header=rows.get(2)?;
        let pad=header.starts_with("R3 ");
        (pad || header.starts_with("PGUP/PGDN ")).then_some(Self::Pages(sign?,pad))
    }
    fn at(self,row:usize,col:usize,wheel:Option<Page>)->Option<Choice>{
        if let Self::Pages(_,pad)=self {
            if let Some(page)=wheel {return (2..12).contains(&row).then_some(Choice::Page(page));}
            if row!=2 {return None;}
            return match (pad,col) {
                (true,0..=1)=>Some(Choice::Page(Page::Cycle)),
                (false,0..=3)=>Some(Choice::Page(Page::Previous)),
                (false,5..=8)=>Some(Choice::Page(Page::Next)),
                _=>None,
            };
        }
        if wheel.is_some(){return None;}
        self.pick(row)
    }
    fn pick(self,row:usize)->Option<Choice>{
        match self {
            Self::Pages(..)=>None,
            Self::Bus(_,first,end)=>{
                let stop=first.checked_add(row.checked_sub(3)?)?;
                (stop<end).then_some(Choice::Bus(stop))
            }
            Self::Tram(_,_,_,true) if row==DUTY_ROW => Some(Choice::Duty),
            Self::Tram(_,stops,n,_)=>{
                let index=row.checked_sub(3)?;
                stops.get(..n)?.get(index).copied().map(Choice::Tram)
            }
            Self::Turn(_,options)=>{
                let i=row.checked_sub(4)?;
                options.get(i)?.map(|_|Choice::Turn([1,0,-1][i]))
            }
        }
    }
}

#[derive(Clone, Copy)]
pub struct Card {
    revision:u64,
    offset:usize,
    choices:Choices,
}
impl Card {
    pub(super) fn duty_rect(&self, renderer:&sop_render::Renderer)->Option<[f64;4]> {
        if self.choices.pick(DUTY_ROW)!=Some(Choice::Duty) {return None;}
        renderer.hud_layout()?.row_rect(self.offset+DUTY_ROW)
    }
    pub fn published(renderer:&sop_render::Renderer,rows:&[String],choices:Option<Choices>)->Option<Self>{
        let choices=choices?;
        let visible=renderer.hud_lines()?;
        if !visible.ends_with(rows){return None;}
        Some(Self {revision:renderer.hud_layout()?.revision,offset:visible.len()-rows.len(),choices})
    }
}
impl crate::App {
    pub(super) fn page_sign(&self)->Option<usize>{
        if !self.platform_eligible() || self.game.paused || self.taxi.busy()
            || self.tram_service.owner.as_ref().is_some_and(|o|o.board.selected().is_some()) {
            return None;
        }
        self.bus_service.owner.as_ref()?.board.selected
    }
    pub(super) fn page_board(&mut self,action:Page)->bool{
        let Some(sign)=self.page_sign() else{return false;};
        let owner=self.bus_service.owner.as_ref().unwrap();
        self.departures.page_input(sign,owner.shown(),action)
    }
    pub(super) fn transit_pick(&self,x:f64,y:f64,wheel:Option<Page>)->Option<Choice>{
        let card=self.transit_card?;
        let gpu=self.gpu.as_ref()?;
        let layout=gpu.renderer.hud_layout()?;
        let size=self.window.as_ref()?.inner_size();
        if card.revision!=layout.revision || (size.width,size.height)!=(layout.width,layout.height)
            || (gpu.config.width,gpu.config.height)!=(layout.width,layout.height){return None;}
        let (row,col)=layout.cell_at(x,y)?;
        let choice=card.choices.at(row.checked_sub(card.offset)?,col,wheel)?;
        if choice==Choice::Duty && self.tram_inspection_decision(){return None;}
        let live=match choice {
            Choice::Page(_)=>Choices::board(self.page_sign(),gpu.renderer.hud_lines()?.get(card.offset..)?),
            Choice::Bus(_)=>Choices::bus(self.bus_service.owner.as_ref()?,self.city_traffic.as_ref()?),
            _=>Choices::tram(&self.tram_service),
        };
        (live==Some(card.choices)).then_some(choice)
    }
    // Both Source strips act on pointerdown. A release must never replay it.
    pub(super) fn transit_press(&mut self,choice:Choice)->anyhow::Result<()>{
        use anyhow::Context;
        if self.profile_frame_pending() && !matches!(choice, Choice::Page(_)) {
            let strip = self.transit_card.context("missing transit strip")?.choices;
            self.retain_strip(choice, strip)?;
            self.transit_card = None;
            return Ok(());
        }
        match choice {
            Choice::Page(page)=>{self.page_board(page);}
            Choice::Bus(stop)=>{
                let traffic=self.city_traffic.as_ref().context("missing bus population")?;
                self.bus_service.owner.as_mut().context("missing bus seat")?.ride.select(traffic.core_traffic(),stop)?;
            }
            Choice::Duty=>{
                // Use the ordinary legal relief command. It rechecks the
                // live seat, dwell, inspector and transaction before starting.
                self.tram_key(KeyCode::KeyJ)?;
            }
            Choice::Tram(stop)=>{
                let owner=self.tram_service.owner.as_mut().context("missing tram seat")?;
                let (stops,n)=owner.ride.upcoming(&owner.service)?;
                anyhow::ensure!(stops[..n].contains(&stop),"tram stop no longer ahead");
                owner.ride.destination=(owner.ride.destination!=Some(stop)).then_some(stop);
            }
            Choice::Turn(turn)=>{
                let owner=self.tram_service.owner.as_mut().context("missing manual tram")?;
                let id=owner.ride.vehicle.context("missing tram identity")?;
                owner.service.actor_mut(id).and_then(|a|a.manual.as_mut()).context("missing tram driver")?.choose(turn);
            }
        }
        self.transit_card=None;
        if let Some(w)=&self.window{w.request_redraw();}
        Ok(())
    }
}

#[cfg(test)]
mod strip_tests{
    use super::*;
    #[test]
    fn pages_accept_only_the_visible_controls_and_wheel_inside_the_board(){
        let mut rows=[String::new(),String::new(),"PGUP/PGDN 2/4  BUSES FROM R3".into()];
        let board=Choices::board(Some(42),&rows).unwrap();
        for col in 0..28 {
            let want=match col {0..=3=>Some(Page::Previous),5..=8=>Some(Page::Next),_=>None};
            assert_eq!(board.at(2,col,None),want.map(Choice::Page));
            assert_eq!(board.at(3,col,None),None);
        }
        for row in 0..14 {
            assert_eq!(board.at(row,0,Some(Page::Next)),(2..12).contains(&row).then_some(Choice::Page(Page::Next)));
        }
        assert_ne!(Some(board),Choices::board(Some(43),&rows));
        rows[2]="R3 2/4  BUSES FROM R3".into();
        assert_eq!(Choices::board(Some(42),&rows).unwrap().at(2,1,None),Some(Choice::Page(Page::Cycle)));
        rows[2]="BUSES FROM PGUP/PGDN".into();
        assert_eq!(Choices::board(Some(42),&rows),None);
    }
    #[test]
    fn relief_press_needs_the_current_open_offer_and_ignores_fares_and_scroll(){
        let seat=|available|Choices::Tram(TramId(417),[8,9,10,11,12,13],6,available);
        assert_ne!(seat(false),seat(true));
        for row in 9..=12 {
            assert_eq!(seat(false).at(row,7,None),None);
            assert_eq!(seat(true).at(row,7,None),(row==DUTY_ROW).then_some(Choice::Duty));
            assert_eq!(seat(true).at(row,7,Some(Page::Cycle)),None);
        }
        assert_eq!(seat(true).at(8,3,None),Some(Choice::Tram(13)));
    }
    #[test]
    fn looped_stops_and_signed_turns_never_select_a_blank_or_fare_row(){
        let id=TramId(7);
        let stops=Choices::Tram(id,[8,9,0,1,0,0],4,false);
        for (row,want) in [(2,None),(3,Some(8)),(4,Some(9)),(5,Some(0)),(6,Some(1)),(7,None),(9,None)]{
            assert_eq!(stops.pick(row),want.map(Choice::Tram));
        }
        let turns=Choices::Turn(id,[Some(50),None,Some(4)]);
        assert_eq!(turns.pick(4),Some(Choice::Turn(1)));
        assert_eq!(turns.pick(5),None);
        assert_eq!(turns.pick(6),Some(Choice::Turn(-1)));
        assert!(!junction(400.,2)&&!junction(30.,1)&&junction(399.9,2));
        assert_eq!((distance(125.),distance(-17.)),(130.,0.));
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::native_gamepad::{Context,Raw,State};

    fn wait_scale(previous: f64, dt: f64, eta: Option<f64>, coming: bool, held: bool, movement: f64) -> f64 {
        wait_frame(previous, dt, eta, coming, held, movement).0
    }

    #[test]
    fn board_sampling_follows_the_walker_without_requiring_a_foot_prompt() {
        let mut game = sop_core::play::Game::default();
        for driving in [false, true] {
            game.driving = driving;
            for tram in [false, true] {
                for aircraft in [false, true] {
                    assert_eq!(sample_board(&game, tram, aircraft), !(driving || tram || aircraft));
                }
            }
        }
        game.walker_support.level = Some(sop_core::support::ROOFTOP);
        game.driving = false;
        assert!(!sample_board(&game, false, false));
    }

    #[test]
    fn street_stick_walk_releases_fast_wait_before_world_steps() {
        use sop_core::play::{Game, View};
        let mut game = Game::default();
        game.orbit_yaw = 0.4;
        let mut pad = State::default();
        for y in [-1., -0.5, 0.5, 1.] {
            let frame = pad.poll(Some(Raw { axes: [0., y, 0., 0.], buttons: 1, ..Default::default() }),
                true, Context::Gameplay, true, 1./60.);
            let input = frame.controls;
            assert_eq!(input.throttle, 0.);
            for view in [View::Eye, View::Third, View::Overhead] {
                game.view = view;
                let movement = wait_movement(&game, input, true);
                for (eta, coming) in [(Some(12.), false), (None, true)] {
                    let (_, waiting) = wait_frame(1., 1./60., eta, coming, true, movement);
                    assert_eq!(waiting, view == View::Overhead);
                }
                assert_eq!(wait_movement(&game, input, false), input.throttle);
                assert_eq!(game.orbit_yaw, 0.4);
            }
        }
    }

    #[test]
    fn passenger_repeats_are_navigation_only() {
        for key in [KeyCode::KeyW, KeyCode::KeyS, KeyCode::ArrowUp, KeyCode::ArrowDown] {
            assert!(repeat_stop(key, false, false));
            assert!(!repeat_stop(key, true, false));
            assert!(!repeat_stop(key, false, true));
        }
        for key in [KeyCode::KeyE, KeyCode::Space, KeyCode::KeyB, KeyCode::Digit1, KeyCode::KeyF] {
            assert!(!repeat_stop(key, false, false));
        }
    }

    #[test]
    fn wait_intent_is_immediate_even_while_the_clock_is_easing() {
        let (scale, waiting) = wait_frame(1., 1./60., Some(8.), true, true, 0.);
        assert!(waiting && scale > 1.);
        let (next, waiting) = wait_frame(scale, 1./60., Some(8.), false, true, 0.);
        assert!(!waiting && next > 1.);
    }

    #[test]
    fn platform_and_cab_share_one_ramp_and_release_without_a_board() {
        let dt = 1. / 60.;
        let first = wait_scale(1., dt, Some(9.), false, true, 0.);
        assert_eq!(first, 1.275);
        let cab = wait_scale(first, dt, Some(8.), true, true, 0.);
        let bus = wait_scale(first, dt, Some(f64::INFINITY), false, true, 0.);
        assert_eq!(cab, bus);
        assert!(cab > first);
        assert_eq!(wait_scale(cab, 0., None, false, false, 0.), cab);
        let released = wait_scale(cab, dt, None, false, true, 0.);
        assert!(released < cab && released > 1.);
        assert_eq!(released, wait_scale(cab, dt, Some(8.), false, true, 0.));
        assert_eq!(released, wait_scale(cab, dt, Some(20.), true, true, -1.));
        assert_eq!(released, wait_scale(cab, dt, None, true, false, 0.));
        assert_eq!(wait_scale(1.01, dt, None, false, false, 0.), 1.);
    }

    #[cfg(feature="rapier-physics")]
    #[test]
    fn alternating_departures_preserve_all_rapier_ticks_across_a_ride() {
        let mut clock = crate::native_physics_main::clock::TransitClock::default();
        let dt = 1. / 60.;
        let mut scale = 1.;
        let mut total = 0.;
        let mut ticks = 0;
        for i in 0..540 {
            let riding = (270..375).contains(&i);
            let board = (i < 90 || (180..270).contains(&i)).then_some(18.);
            let coming = (90..180).contains(&i);
            scale = wait_scale(scale, dt, board, coming, true, 0.);
            let chosen = if riding { 6. } else { scale };
            let source = sop_core::trams::WorldSteps::new(dt, chosen, false).unwrap();
            let step = clock.steps(source, 1.0).unwrap();
            assert_eq!(step.real_dt, dt);
            assert_eq!(step.dt, dt);
            ticks += step.count;
            total += chosen * dt;
            assert!((ticks as f64 * dt + clock.remainder() - total).abs() < 1e-9);
        }
        assert_eq!(scale, 1.);
    }

    #[test]
    fn standard_pad_uses_the_same_stop_steps_and_wait_release() {
        let mut pad=State::default();
        for (button,key) in [(12,KeyCode::ArrowUp),(13,KeyCode::ArrowDown),(0,KeyCode::Space),
            (2,KeyCode::KeyE),(5,KeyCode::KeyF),(3,KeyCode::KeyQ),(11,KeyCode::KeyX),
            (4,KeyCode::ShiftLeft),(15,KeyCode::KeyJ),(1,KeyCode::KeyB)] {
            let frame=pad.poll(Some(Raw{buttons:1<<button,..Default::default()}),true,Context::Gameplay,true,1./60.);
            let down=frame.changes().find(|c|c.down).unwrap().key;
            assert_eq!(down,key);
            assert_eq!(stop_step(down),match button {12=>Some(-1),13=>Some(1),_=>None});
            if button==0 {
                assert!(wait_held(false,down==KeyCode::Space,false));
                assert!(!wait_held(false,true,true));
                let lost=pad.poll(None,false,Context::Gameplay,true,1./60.);
                assert!(lost.changes().any(|c|!c.down && c.key==KeyCode::Space));
            }
            pad.poll(Some(Raw::default()),true,Context::Gameplay,true,1./60.);
        }
        assert_eq!(stop_step(KeyCode::KeyW),Some(-1));
        assert_eq!(stop_step(KeyCode::KeyS),Some(1));
        assert!(wait_held(true,false,false));
        assert!(!wait_held(false,false,false));
    }
}
