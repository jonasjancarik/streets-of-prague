//! main.ts showBanner for tickets, weather and radio. The existing ride owns
//! eligibility and the wallet remains the sole payment and expiry authority.
use sop_render::car_environment::frame::titles::Banner;
use sop_app::{persistence::{live::TicketCapture, preferences::Lang}, progress::Progress};
use sop_core::money::{PidRide, PidState, TicketKind};

pub(crate) use crate::native_banner::TicketNotice;
impl TicketNotice {
    pub fn wasted(&mut self, lang: Lang) {
        self.show(if lang == Lang::Cs { "Zabit" } else { "Wasted" });
        self.style = Banner::Alert;
        self.left = 3.5;
    }
    pub fn busted(&mut self, fare: Option<f64>, lang: Lang) {
        use std::fmt::Write;
        let cs = lang == Lang::Cs;
        if let Some(paid) = fare {
            self.show(if cs { "Zatčení · pokuta za jízdu bez jízdenky: " }
                else { "Busted · fine for riding without a ticket: " });
            write!(self.text, "{}", sop_core::money::kc(paid, cs)).unwrap();
        } else {
            self.show(if cs { "Dostali tě" } else { "Busted" });
        }
        self.style = Banner::Alert;
        self.left = 3.5;
    }
    pub fn job(&mut self, event: Option<crate::native_mission_runtime::JobBanner>, lang: Lang) {
        use crate::native_mission_hud::{failure, title};
        use crate::native_mission_runtime::JobBanner;
        use std::fmt::Write;
        let cs = lang == Lang::Cs;
        match event {
            Some(JobBanner::Done(family, paid)) => {
                self.show(if cs { "Hotovo · " } else { "Job done · " });
                write!(self.text, "{}: +{}", title(lang, family), sop_core::money::kc(paid, cs)).unwrap();
            }
            Some(JobBanner::Failed(reason)) => {
                self.show(if cs { "Nepovedlo se · " } else { "Job failed · " });
                self.text.push_str(failure(lang, reason));
                self.left = 3.5;
                self.style = Banner::Alert;
            }
            None => {}
        }
    }
    pub fn inspection(&mut self, pending: &mut crate::native_police::inspector::notice::Notice, lang: Lang) {
        use crate::native_police::inspector::notice::Notice;
        let cs = lang == Lang::Cs;
        match std::mem::take(pending) {
            Notice::None => {}
            Notice::Called => self.show(if cs { "Revizor zavolal policii" } else { "The inspector called the police" }),
            Notice::Fined(paid) => {
                let partial = paid < sop_core::money::FINE;
                self.show(match (cs, partial) {
                    (true, true) => "Revize bez jízdenky: revizor si vzal všechno, co ti zbylo (",
                    (true, false) => "Revize! Pokuta za jízdu bez jízdenky: ",
                    (false, true) => "Ticket inspection! You had no ticket, so they took all your money (",
                    (false, false) => "Ticket inspection! Fine for riding without a ticket: ",
                });
                use std::fmt::Write;
                write!(self.text,"{}",sop_core::money::kc(paid,cs)).unwrap();
                if partial { self.text.push(')'); }
                self.style = Banner::Alert;
                self.left = 3.5;
            }
        }
    }
    pub fn aircraft_save(&mut self, lang: Lang) {
        self.show(if lang == Lang::Cs { "Před uložením vystup z vrtulníku" }
            else { "Get out of the helicopter before saving" });
    }
    pub fn metro_station(&mut self, name: &str) {
        self.show(name);
    }
    pub fn seated(&mut self, variant:Option<&sop_core::vehicle::VariantIdentity>) {
        if let Some(v)=variant{
            // Source variantName formats the three fields only for display.
            self.show("");
            self.text.extend(v.name.chars().map(|c|if c=='|' {' '} else {c}));
            self.style=Banner::Card;
        }
    }
    pub fn car_fire(&mut self,lang:Lang){
        self.show(if lang==Lang::Cs{"Auto hoří!"}else{"Your car is on fire!"});
        self.style=Banner::Alert;
        self.left=3.5;
    }
    pub fn taxi_fare(&mut self,firm:sop_core::traffic::taxi::Firm,paid:f64,lang:Lang){
        use sop_core::traffic::taxi::Firm;
        use std::fmt::Write;
        let name=match firm{Firm::Street=>"Taxi",Firm::Zipp=>"Zipp",Firm::Hopla=>"Hopla"};
        let cs=lang==Lang::Cs;
        self.show(if cs{"Jízdné "}else{""});
        self.text.push_str(name);
        if !cs {self.text.push_str(" fare");}
        write!(self.text,": {}",sop_core::money::kc(paid,cs)).unwrap();
    }
    pub fn radio_failed(&mut self,station:&str,lang:Lang){
        self.show(station);
        self.text.push_str(if lang==Lang::Cs{" teď nehraje"}else{" isn’t playing right now"});
        self.style=Banner::Alert;
        self.left=3.5;
    }
    pub fn bridge_splash(&mut self,lang:Lang){
        self.show(if lang==Lang::Cs{"Po pádu do vody jsi zpátky na mostě"}else{"Back where you went over after a splash"});
    }
    pub fn splash(&mut self, helicopter:bool, lang:Lang) {
        self.show(match (helicopter,lang) {
            (true,Lang::Cs)=>"Zpátky na souši",
            (true,_)=>"Back on dry land",
            (false,Lang::Cs)=>"Po pádu do vody jsi zpátky na místě odrazu",
            (false,_)=>"Back where you jumped after a splash",
        });
    }
    pub fn tram_taken(&mut self, lang:Lang) {
        self.show(if lang==Lang::Cs {"Tramvaj je tvoje"}else{"You took over the tram"});
    }
    pub fn bus_lost(&mut self, lang:Lang) {
        self.show(if lang==Lang::Cs {"Autobus dál nepokračuje, vystupuješ"}else{"The bus stopped running. You got off"});
    }
    pub fn bus_doors(&mut self, result:crate::native_stop_waiting::DoorAction<'_>, lang:Lang) {
        use crate::native_stop_waiting::DoorAction::*;
        match (result,lang) {
            (Closed|Busy,_)=>{},
            (NoStop,Lang::Cs)=>self.show("Dveře otevřeš, až zastavíš u označníku zastávky"),
            (NoStop,_)=>self.show("Pull up by a bus stop’s sign to open the doors"),
            (Moving,Lang::Cs)=>self.show("Nejdřív zastav, pak otevři dveře"),
            (Moving,_)=>self.show("Stop the bus to open the doors"),
            (Opened(stop),_)=>{
                self.show(if lang==Lang::Cs {"Dveře otevřené, "}else{"Doors open at "});
                self.text.push_str(stop);
            }
        }
    }
    pub fn switch_beacon(&mut self, value:&mut Option<sop_core::driving::Beacon>,lang:Lang) {
        use sop_core::driving::Beacon::*;
        let next=match value.unwrap_or(Lights) { Lights=>Siren,Siren=>Off,Off=>Lights };
        *value=Some(next);
        self.show(match (next,lang) {
            (Lights,Lang::Cs)=>"Majáky zapnuté, siréna vypnutá",
            (Lights,_)=>"Lights on, siren off",
            (Siren,Lang::Cs)=>"Majáky a siréna zapnuté",
            (Siren,_)=>"Lights and siren on",
            (Off,Lang::Cs)=>"Majáky a siréna vypnuté",
            (Off,_)=>"Lights and siren off",
        });
    }
    pub fn graphics(&mut self, label: Option<&'static str>, lang: Lang) {
        self.show("");
        self.text = match (label,lang) {
            (Some(value),Lang::Cs)=>format!("Grafika: {}",sop_app::settings::text(lang,value)),
            (Some(value),_)=>format!("Graphics: {value}"),
            (None,Lang::Cs)=>"Grafika beze změny".into(),
            (None,_)=>"Graphics unchanged".into(),
        };

    }
    pub fn radio(&mut self, station: Option<&str>, lang: Lang) {
        self.show(station.unwrap_or(if lang==Lang::Cs { "Rádio vypnuto" } else { "Radio off" }));
    }
    pub fn cycle_weather(&mut self, weather: &mut sop_core::weather::Weather, lang: Lang) {
        weather.cycle();
        let name = sop_app::weather_settings::Choice::Fixed(weather.kind()).label(lang);
        self.show("");
        self.text = if lang==Lang::Cs { format!("Počasí: {name}") } else { format!("Weather: {name}") };

    }
    pub fn buy(&mut self, pid: &mut PidRide, progress: &mut Progress, kind: TicketKind, lang: Lang) -> bool {
        if !matches!(pid.state, Some(PidState::Grace | PidState::Dodging)) {
            return false;
        }
        let bought=pid.buy(&mut progress.wallet, progress.clock.t, kind);
        self.sale(progress,kind,lang,bought)
    }
    pub fn machine(&mut self,progress:&mut Progress,kind:TicketKind,lang:Lang)->bool {
        let bought=progress.wallet.buy_ticket(progress.clock.t,kind);
        self.sale(progress,kind,lang,bought)
    }
    fn sale(&mut self,progress:&mut Progress,kind:TicketKind,lang:Lang,bought:bool)->bool {
        let price=kind.price;
        self.show("");
        self.text = if bought {
            progress.ticket_capture = TicketCapture::Purchased;
            let (duration, unit) = sop_app::hud::ticket_label(kind);
            if lang == Lang::Cs {
                format!("Jízdenka na {duration} {unit}: {price} Kč")
            } else {
                format!("Ticket for {duration} {unit}: {price} Kč")
            }
        } else if lang == Lang::Cs {
            format!("Nemáš dost peněz na jízdenku ({price} Kč)")
        } else {
            format!("Not enough money for a ticket ({price} Kč)")
        };
        bought
    }

}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn title_waits_for_the_actual_alert_then_uses_its_own_six_seconds() {
        let mut areas=crate::native_car_environment::CarAreas::new().unwrap();
        let mut alert=crate::native_ticket_notice::TicketNotice::default();
        alert.wasted(sop_app::persistence::preferences::Lang::En);
        for half in 1..=7 {
            for _ in 0..8 {
                areas.update_title(0.,[0.,0.],true,false,||panic!("redraw"));
            }
            alert.advance(0.5);
            areas.update_title(0.5,[0.,0.],alert.message().is_some(),false,||Some("Újezd"));
            assert_eq!(areas.title().is_some(),half==7);
        }
        assert_eq!(areas.title().unwrap().text(),"Újezd");
        areas.update_title(5.5,[0.,0.],false,false,||Some("Újezd"));
        assert!(areas.title().unwrap().alpha>0.);
        areas.update_title(0.5,[0.,0.],false,false,||Some("Újezd"));
        assert!(areas.title().is_none());
    }
    #[test]
    fn recovery_alerts_replace_earlier_messages_and_distinguish_zero_fares() {
        let mut n = TicketNotice::default();
        for (lang, wasted, busted, fare) in [
            (Lang::Cs,"Zabit","Dostali tě","Zatčení · pokuta za jízdu bez jízdenky: "),
            (Lang::En,"Wasted","Busted","Busted · fine for riding without a ticket: ")
        ] {
            n.show("earlier");
            n.wasted(lang);
            assert_eq!(n.picture().unwrap().text(), wasted);
            assert_eq!(n.style, Banner::Alert);
            n.advance(3.);
            assert_eq!(n.picture().unwrap().alpha, 0.5);
            for paid in [0., 12., sop_core::money::FINE_LATE] {
                n.busted(Some(paid), lang);
                assert_eq!(n.picture().unwrap().text(), format!("{fare}{}", sop_core::money::kc(paid,lang==Lang::Cs)));
                assert_eq!(n.style, Banner::Alert);
            }
            n.busted(None, lang);
            assert_eq!(n.message(),Some(busted));
            n.advance(3.5);
            assert!(n.message().is_none());
        }
    }

    #[test]
    fn job_notifications_keep_source_titles_amounts_and_alert_order() {
        use crate::native_mission_runtime::JobBanner::{Done, Failed};
        use sop_core::taxi_mission::{Failure, Family::*};
        let mut banner = TicketNotice::default();
        for (family, en, cs) in [
            (Taxi,"Taxi fare","Taxikaření"), (Courier,"Courier run","Kurýrní zásilka"),
            (Tram,"Tram shift","Směna v tramvaji"), (Fire,"Fire call","Výjezd k požáru"),
            (Ambulance,"Patient run","Převoz pacienta"), (Fetch,"Bring a car","Přivez auto"),
            (Tour,"Sightseeing tour","Vyhlídková jízda"), (Wreck,"Settle a debt","Vyrovnat dluh"),
            (Getaway,"Getaway","Útěk")
        ] {
            for (lang, expected) in [(Lang::En, format!("Job done · {en}: +12,345 Kč")),
                (Lang::Cs, format!("Hotovo · {cs}: +12 345 Kč"))] {
                banner.job(Some(Done(family, 12345.)), lang);
                assert_eq!(banner.picture().unwrap().text(), expected);
                assert_eq!(banner.style, Banner::Normal);
                assert_eq!(banner.left, 2.6);
            }
        }
        banner.job(Some(Failed(Failure::FireExploded)), Lang::Cs);
        banner.advance(1.);
        banner.job(None, Lang::En);
        assert_eq!(banner.picture().unwrap().text(), "Nepovedlo se · Auto vybuchlo dřív, než se ho podařilo uhasit");
        assert_eq!(banner.left, 2.5);
        assert_eq!(banner.style, Banner::Alert);
        banner.job(Some(Failed(Failure::Timeout)), Lang::En);
        assert_eq!(banner.message(), Some("Job failed · You ran out of time"));
        banner.advance(3.5);
        assert!(banner.picture().is_none());
    }

    #[test]
    fn fast_ride_arrival_uses_unscaled_seconds_and_yields_to_the_next_banner() {
        let mut banner = TicketNotice::default();
        for scale in [1., 8.] {
            banner.show("You have arrived");
            banner.arrival = Some((sop_core::satnav::Arrival::Picked, 12.6));
            let steps = sop_core::trams::WorldSteps::new(0.05, scale, false).unwrap();
            assert!(scale == 1. || steps.count > 1);
            for _ in 0..50 {
                banner.advance(steps.real_dt);
            }
            assert!(banner.arrival.is_some());
            assert!((banner.picture().unwrap().alpha-0.1).abs() < 1e-6);
            banner.advance(0.11);
            assert!(banner.arrival.is_none() && banner.message().is_none());
        }
        banner.show("Jsi v cíli");
        banner.arrival = Some((sop_core::satnav::Arrival::Picked, 32.6));
        banner.radio(None,Lang::Cs);
        assert!(banner.arrival.is_none());
        assert_eq!(banner.message(),Some("Rádio vypnuto"));
    }

    #[test]
    fn inspector_debit_replaces_call_once_and_fades_without_replaying() {
        use crate::native_police::inspector::notice::Notice;
        let mut pending = Notice::default();
        let mut banner = TicketNotice::default();
        pending.called();
        banner.inspection(&mut pending, Lang::En);
        assert_eq!(banner.message(), Some("The inspector called the police"));
        banner.advance(2.59);
        assert!(banner.picture().is_some());
        banner.advance(0.02);
        assert!(banner.message().is_none());
        pending.called();
        pending.fined(0.);
        banner.inspection(&mut pending, Lang::En);
        assert_eq!(banner.message(), Some("Ticket inspection! You had no ticket, so they took all your money (0 Kč)"));
        assert_eq!(banner.style, Banner::Alert);
        banner.advance(3.1);
        banner.inspection(&mut pending, Lang::Cs);
        assert!(banner.message().unwrap().ends_with("(0 Kč)"));
        banner.advance(0.41);
        assert!(banner.message().is_none());
        pending.fined(sop_core::money::FINE);
        banner.inspection(&mut pending, Lang::Cs);
        assert_eq!(banner.message(),Some("Revize! Pokuta za jízdu bez jízdenky: 1 200 Kč"));
        pending.fined(19.);
        banner.inspection(&mut pending, Lang::Cs);
        assert_eq!(banner.message(),Some("Revize bez jízdenky: revizor si vzal všechno, co ti zbylo (19 Kč)"));
    }

    #[test]
    fn first_save_after_each_pid_purchase_reopens_with_exact_wallet_and_expiry() {
        crate::saves::tests::check_pid_purchase_roundtrip(|pid, progress, kind| {
            TicketNotice::default().buy(pid, progress, kind, Lang::Cs);
        });
    }
    use sop_core::{clock::PragueTime, money::TICKETS};

    #[test]
    fn ordinary_notices_follow_source_actions_and_share_one_timer(){
        use sop_core::driving::Beacon;
        use crate::native_stop_waiting::DoorAction;
        let mut n=TicketNotice::default();
        let mut value=None;
        for (next,text) in [(Beacon::Siren,"Lights and siren on"),(Beacon::Off,"Lights and siren off"),(Beacon::Lights,"Lights on, siren off")]{
            n.switch_beacon(&mut value,Lang::En);
            assert_eq!(value,Some(next));
            assert_eq!(n.message(),Some(text));
        }
        n.car_fire(Lang::Cs);
        n.advance(3.);
        let title=n.picture().unwrap();
        assert_eq!((title.text(),title.alpha),("Auto hoří!",0.5));
        n.radio_failed("Radiožurnál",Lang::Cs);
        assert_eq!(n.message(),Some("Radiožurnál teď nehraje"));
        n.bus_doors(DoorAction::Opened("Újezd"),Lang::Cs);
        n.advance(2.);
        n.bus_doors(DoorAction::Closed,Lang::Cs);
        assert_eq!(n.message(),Some("Dveře otevřené, Újezd"));
        n.advance(0.61);
        assert_eq!(n.message(),None);
        n.splash(false,Lang::En);
        assert_eq!(n.message(),Some("Back where you jumped after a splash"));
        n.splash(true,Lang::Cs);
        assert_eq!(n.message(),Some("Zpátky na souši"));
    }
    #[test]
    fn only_a_named_seat_replaces_the_current_banner(){
        use sop_core::vehicle::{profile,FourWheelClass::Hatch};
        let mut n=TicketNotice::default();
        n.car_fire(Lang::En);
        n.seated(profile(Hatch,None).unwrap().variant.as_ref());
        assert_eq!(n.style,Banner::Alert);
        let hatch=profile(Hatch,Some("Schade|Vima|1.2")).unwrap();
        n.seated(hatch.variant.as_ref());
        assert_eq!((n.style,n.message()),(Banner::Card,Some("Schade Vima 1.2")));
        assert_eq!(hatch.variant.unwrap().name,"Schade|Vima|1.2");
        n.radio(None,Lang::En);
        assert_eq!(n.style,Banner::Normal);
    }
    fn progress() -> Progress {
        Progress::new(PragueTime { day: 1, seconds: 36000. }, 100.).unwrap()
    }

    #[test]
    fn shortcuts_replace_the_same_banner_and_leave_surface_conditions_gradual() {
        use sop_core::weather::{Kind, Weather, KINDS};
        let season = sop_core::season::Season::at(180.).unwrap();
        let mut weather = Weather::new(Some(Kind::Snow), 43200., season, 17).unwrap();
        let initial = serde_json::to_value(weather.conditions()).unwrap();
        let mut banner = TicketNotice::default();
        for kind in KINDS {
            banner.cycle_weather(&mut weather, Lang::Cs);
            assert_eq!(weather.kind(),kind);
            assert!(weather.fixed && !weather.live);
            assert_eq!(serde_json::to_value(weather.conditions()).unwrap(),initial);
        }
        assert_eq!(banner.message(),Some("Počasí: Sníh"));
        banner.advance(2.);
        banner.radio(Some("Radiožurnál"),Lang::Cs);
        banner.advance(1.);
        assert_eq!(banner.message(),Some("Radiožurnál"));
        banner.radio(None,Lang::En);
        assert_eq!(banner.message(),Some("Radio off"));
        banner.advance(2.6);
        assert_eq!(banner.message(),None);
    }

    #[test]
    fn one_debit_and_notice_per_eligible_ride() {
        for (ticket, label) in TICKETS.into_iter().zip(["30 min", "90 min", "24 h", "72 h"]) {
            for (lang, prefix) in [(Lang::Cs, "Jízdenka na"), (Lang::En, "Ticket for")] {
                let mut p = progress();
                let mut pid = PidRide::default();
                let mut notice = TicketNotice::default();
                let start = p.wallet.balance;
                pid.board(&mut p.wallet, p.clock.t);
                notice.buy(&mut pid, &mut p, ticket, lang);
                let expected = format!("{prefix} {label}: {} Kč", ticket.price);
                assert_eq!(notice.message(), Some(expected.as_str()));
                assert!(matches!(p.ticket_capture, TicketCapture::Purchased));
                notice.advance(2.);
                notice.buy(&mut pid, &mut p, TICKETS[0], Lang::En);
                assert_eq!(p.wallet.balance, start - ticket.price);
                let held = p.wallet.held().unwrap();
                assert_eq!((held.from, held.minutes), (p.clock.t, ticket.minutes));
                notice.advance(0.);
                assert_eq!(notice.message(), Some(expected.as_str()));
                notice.advance(0.61);
                assert_eq!(notice.message(), None);
            }
        }
    }

    #[test]
    fn taxi_banner_uses_actual_wallet_payment_and_the_shared_notice_lifetime(){
        use sop_core::traffic::taxi::Firm;
        let mut notice=TicketNotice::default();
        for (firm,lang,expected) in [
            (Firm::Street,Lang::En,"Taxi fare: 37 Kč"),
            (Firm::Zipp,Lang::Cs,"Jízdné Zipp: 37 Kč"),
            (Firm::Hopla,Lang::En,"Hopla fare: 37 Kč"),
        ]{
            let mut p=progress();
            p.wallet.balance=37.;
            let paid=p.wallet.take(f64::from(firm.fare(1000.).unwrap()),"taxi");
            notice.taxi_fare(firm,paid,lang);
            assert_eq!(p.wallet.balance,0.);
            assert_eq!(notice.message(),Some(expected));
            notice.advance(2.61);
            assert_eq!(notice.message(),None);
        }
    }

    #[test]
    fn rejection_keeps_the_ride_and_save_state() {
        for (lang, message) in [
            (Lang::Cs, "Nemáš dost peněz na jízdenku (46 Kč)"),
            (Lang::En, "Not enough money for a ticket (46 Kč)"),
        ] {
            let mut p = progress();
            p.wallet.balance = 45.;
            p.ticket_capture = TicketCapture::Expired;
            let mut pid = PidRide::default();
            let mut notice = TicketNotice::default();
            for state in [None, Some(PidState::Checked), Some(PidState::Ticket)] {
                pid.state = state;
                notice.buy(&mut pid, &mut p, TICKETS[1], lang);
                assert_eq!(notice.message(), None);
            }
            pid.state = Some(PidState::Dodging);
            notice.buy(&mut pid, &mut p, TICKETS[1], lang);
            assert_eq!(notice.message(), Some(message));
            assert_eq!(pid.state, Some(PidState::Dodging));
            assert_eq!(p.wallet.balance, 45.);
            assert!(p.wallet.held().is_none());
            assert!(matches!(p.ticket_capture, TicketCapture::Expired));
            notice.buy(&mut pid, &mut p, TICKETS[0], lang);
            assert_eq!(p.wallet.balance, 9.);
            assert!(matches!(p.ticket_capture, TicketCapture::Purchased));
        }
    }
}
