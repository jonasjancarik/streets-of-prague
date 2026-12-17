//! The same Source passenger/stop HUD in both hosts; no gameplay mutation.
#[path = "native_departure.rs"]
pub(crate) mod departure;

#[cfg(target_arch="wasm32")]
pub fn rows<'a>(o:&crate::native_buses::State,traffic:&crate::native_traffic::NativeTraffic,(lang,touch):(sop_app::persistence::preferences::Lang,bool),balance:f64,driven:Option<(sop_core::city_identity::CityActorId,f64,bool)>,pid:&sop_core::money::PidRide,rows:&'a mut[String;12])->Option<&'a[String]>{
    rows_with_badges(o,traffic,(lang,touch),balance,driven,pid,rows).map(|(rows,_)|rows)
}
pub fn rows_with_badges<'a>(o:&crate::native_buses::State,traffic:&crate::native_traffic::NativeTraffic,(lang,touch):(sop_app::persistence::preferences::Lang,bool),balance:f64,driven:Option<(sop_core::city_identity::CityActorId,f64,bool)>,pid:&sop_core::money::PidRide,rows:&'a mut[String;12])->Option<(&'a[String],sop_render::DepartureBadges)>{
        let mut badges=sop_render::DepartureBadges::default();
        use std::fmt::Write;
        if driven.is_none() && !o.active() && o.board.selected.is_none() {
            return None;
        }
        for r in rows.iter_mut() {
            r.clear();
        }
        let cs = lang == sop_app::persistence::preferences::Lang::Cs;
        let _ = write!(rows[0], "BUS   {}", sop_core::money::kc(balance,cs));
        if let Some((id,speed,open))=driven{
            let _=write!(rows[0],"   {:.0} KM/H",(speed*3.6).round());
            rows[1].push_str(if cs{"E VYSTOUPIT  X DVEŘE"}else{"E GET OUT  X PASSENGER DOORS"});
            if open{rows[2].push_str(if cs{"ČEKÁNÍ NA CESTUJÍCÍ"}else{"WAITING FOR PASSENGERS"});}
            if let Some(i)=o.route_of(id){let l=&o.assets.service.lines[i];let _=write!(rows[3],"{} {}",l.reference,l.destination);}
        }else if o.active() {
            let a = o.ride.actual(traffic.core_traffic()).ok()?;
            let run = a.bus()?;
            badges.ride_bus(rows[0].chars().count()+3,&run.line.reference);
            let _ = write!(
                rows[0],
                "   {}   {:.0} KM/H",
                run.line.reference,
                (a.speed() * 3.6).round()
            );
            rows[1].extend(run.line.destination.chars().take(58));
            for (i, h) in o.ride.upcoming(traffic.core_traffic()).ok()?.enumerate() {
                rows[3 + i].push_str(if o.ride.destination == Some(h) || (i==0 && o.ride.off) {
                    badges.select(3+i);
                    "> "
                } else {
                    "  "
                });
                rows[3 + i].extend(run.line.stops[h].name.chars().take(58));
            }
            rows[9].push_str(if cs {
                "W/S CÍL  SHIFT ZRYCHLIT  F ZA VOLANT"
            } else {
                "W/S DESTINATION  SHIFT SPEED UP  F DRIVER SEAT"
            });
            let first=o.ride.upcoming(traffic.core_traffic()).ok()?.next();
            departure::Journey {
                tram:false,waiting:o.ride.waiting,scale:o.ride.scale,
                at:run.line.stops.get(run.stop).filter(|_|run.dwell>0.).map(|s|s.name.as_str()),
                can_leave:o.ride.can_leave(traffic.core_traffic()).ok()?,
                requested:o.ride.off,next:first.is_some() && o.ride.destination==first,
                destination:o.ride.destination.and_then(|i|run.line.stops.get(i)).map(|s|s.name.as_str()),
            }.draw(rows,cs,touch);
            rows[10].push_str(if pid.on() {
                "1 30MIN 36 KČ  2/B 90MIN 46 KČ  3 24H 140 KČ"
            } else {
                if cs { "JÍZDENKA PLATÍ" } else { "VALID TICKET" }
            });
            if pid.on() {
                let _ = write!(
                    rows[11],
                    "4 72H 340 KČ   {:.0} S",
                    pid.left.max(0.).ceil()
                );
            }
        } else {
            if !touch {departure::platform(&mut rows[1], cs, false, 1., None);}
            for (i, d) in o.board.due.iter().take(6).enumerate() {
                let l = &o.assets.service.lines[d.route];
                badges.bus(i,&l.reference,d.mine);
                let _ = write!(
                    rows[3 + i],
                    "{} {} ",
                    if d.mine { ">" } else { " " },
                    l.reference,
                );
                let eta=rows[3+i].len();
                departure::append(&mut rows[3 + i], cs, d.here, d.eta);
                if let (Some(_), Some(seconds)) = (d.scheduled, d.late) {
                    departure::delay(&mut rows[3 + i], cs, seconds);
                }
                rows[3 + i].push(' ');
                badges.timing(i,eta,rows[3+i].len());
                rows[3 + i].extend(l.destination.chars().take(36));
            }
        }
        Some((&rows[..],badges))

}

#[cfg(test)]
mod controller_tests {
    use crate::native_gamepad::Hints;
    #[test]
    fn bus_exit_preserves_headsign_across_pad_and_keyboard_changes() {
        use crate::native_bus_hud::departure::Journey;
        let mut h=Hints::default();
        for cs in [false,true] {
            for dest in [None, Some("Žluťoučký kůň"), Some("Příliš žluťoučký kůň úpěl ďábelské ódy na dlouhé pražské zastávce")] {
                let mut lines:[String;12]=std::array::from_fn(|_|String::with_capacity(256));
                lines[1].push_str("F TAKE OVER");
                Journey { tram:false, waiting:false, scale:1., at:None, can_leave:false,
                    requested:dest.is_none(), next:false, destination:dest }.draw(&mut lines,cs,false);
                let pad=h.transit(&lines,true,false,false,true);
                assert_eq!(pad[1],lines[1]);
                assert!(pad[9].contains("RB ") && pad[9].chars().count()<=64);
                assert_eq!(pad[9].contains("DPAD"),dest.is_none());
                assert_eq!(pad[9].contains("LB "),dest.is_none());
                assert_eq!(h.transit(&lines,false,false,false,true),lines);
            }
        }
    }

}
