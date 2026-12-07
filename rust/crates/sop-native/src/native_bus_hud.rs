//! The same Source passenger/stop HUD in both hosts; no gameplay mutation.
pub fn rows<'a>(o:&crate::native_buses::State,traffic:&crate::native_traffic::NativeTraffic,lang:sop_app::persistence::preferences::Lang,balance:f64,driven:Option<(sop_core::city_identity::CityActorId,f64,bool)>,pid:&sop_core::money::PidRide,rows:&'a mut[String;12])->Option<&'a[String]>{
        use std::fmt::Write;
        if driven.is_none() && !o.active() && o.board.selected.is_none() {
            return None;
        }
        for r in rows.iter_mut() {
            r.clear();
        }
        let cs = lang == sop_app::persistence::preferences::Lang::Cs;
        let _ = write!(rows[0], "BUS   {balance:.0} KC");
        if let Some((id,speed,open))=driven{
            let _=write!(rows[0],"   {:.0} KM/H",speed*3.6);
            rows[1].push_str(if cs{"E VYSTOUPIT  X DVERE"}else{"E GET OUT  X PASSENGER DOORS"});
            if open{rows[2].push_str(if cs{"CEKANI NA CESTUJICI"}else{"WAITING FOR PASSENGERS"});}
            if let Some(i)=o.route_of(id){let l=&o.assets.service.lines[i];let _=write!(rows[3],"{} {}",l.reference,l.destination);}
        }else if o.active() {
            let a = o.ride.actual(traffic.core_traffic()).ok()?;
            let run = a.bus()?;
            let _ = write!(
                rows[0],
                "   {}   {:.0} KM/H",
                run.line.reference,
                a.speed() * 3.6
            );
            rows[1].extend(run.line.destination.chars().take(58));
            rows[2].push_str(if o.ride.can_leave(traffic.core_traffic()).ok()? {
                if cs { "E VYSTOUPIT" } else { "E GET OFF" }
            } else {
                if cs {
                    "E PRISTI ZASTAVKA"
                } else {
                    "E REQUEST NEXT STOP"
                }
            });
            for (i, h) in o.ride.upcoming(traffic.core_traffic()).ok()?.enumerate() {
                rows[3 + i].push_str(if o.ride.destination == Some(h) {
                    "> "
                } else {
                    "  "
                });
                rows[3 + i].extend(run.line.stops[h].name.chars().take(58));
            }
            rows[9].push_str(if cs {
                "W/S CIL  SHIFT ZRYCHLIT  F ZA VOLANT"
            } else {
                "W/S DESTINATION  SHIFT SPEED UP  F DRIVER SEAT"
            });
            rows[10].push_str(if pid.on() {
                "1 30MIN 36KC  2/B 90MIN 46KC  3 24H 140KC"
            } else {
                if cs { "JIZDENKA PLATI" } else { "VALID TICKET" }
            });
            if pid.on() {
                let _ = write!(
                    rows[11],
                    "4 72H 340KC   {:.0} S",
                    pid.left.max(0.).ceil()
                );
            }
        } else {
            rows[1].push_str(if cs {
                "MEZERNIK CEKAT  E NASTOUPIT"
            } else {
                "HOLD SPACE TO WAIT  E BOARD"
            });
            for (i, d) in o.board.due.iter().take(6).enumerate() {
                let l = &o.assets.service.lines[d.route];
                let _ = write!(
                    rows[3 + i],
                    "{} {} {} {:.0} MIN ",
                    if d.mine { ">" } else { " " },
                    l.reference,
                    if d.here { "HERE" } else { "DUE" },
                    (d.eta / 60.).ceil()
                );
                rows[3 + i].extend(l.destination.chars().take(36));
            }
        }
        Some(&rows[..])

}
