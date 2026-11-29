use serde_json::{Value, json};
use sop_core::{
    clock::{Clock, ClockOptions, PragueTime, TimetableKind},
    money::{
        self, HeldTicket, MoneyEvent, MoneyKind, PidRide, PidState, ResumeVitals, TicketKind,
        Wallet,
    },
};

fn fixture() -> Value {
    serde_json::from_slice(include_bytes!("../../../tests/fixtures/clock-money.json")).unwrap()
}

fn n(value: &Value) -> f64 {
    match value.as_str() {
        Some("@NaN") => f64::NAN,
        Some("@Infinity") => f64::INFINITY,
        Some("@-Infinity") => f64::NEG_INFINITY,
        Some("@-0") => -0.0,
        _ => value.as_f64().unwrap(),
    }
}

fn number(n: f64) -> Value {
    if n.is_nan() {
        json!("@NaN")
    } else if n == f64::INFINITY {
        json!("@Infinity")
    } else if n == f64::NEG_INFINITY {
        json!("@-Infinity")
    } else if n == 0.0 && n.is_sign_negative() {
        json!("@-0")
    } else {
        json!(n)
    }
}

fn compare(actual: &Value, expected: &Value, context: &str) {
    if actual.is_number() && expected.is_number() {
        assert_eq!(
            n(actual).to_bits(),
            n(expected).to_bits(),
            "{context}: {actual} != {expected}"
        );
    } else if let (Some(a), Some(b)) = (actual.as_object(), expected.as_object()) {
        assert_eq!(a.len(), b.len(), "{context}");
        for (key, value) in b {
            compare(&a[key], value, &format!("{context}.{key}"));
        }
    } else if let (Some(a), Some(b)) = (actual.as_array(), expected.as_array()) {
        assert_eq!(a.len(), b.len(), "{context}");
        for (i, (a, b)) in a.iter().zip(b).enumerate() {
            compare(a, b, &format!("{context}[{i}]"));
        }
    } else {
        assert_eq!(actual, expected, "{context}");
    }
}

fn ticket(value: &Value) -> Option<HeldTicket> {
    value.as_object().map(|_| HeldTicket {
        from: n(&value["from"]),
        minutes: n(&value["minutes"]),
    })
}
fn kind(value: &Value) -> TicketKind {
    value.as_object().map_or(money::TICKET, |_| TicketKind {
        minutes: n(&value["minutes"]),
        price: n(&value["price"]),
    })
}
fn held(w: &Wallet) -> Value {
    w.held().map_or(
        Value::Null,
        |t| json!({"from":number(t.from),"minutes":number(t.minutes)}),
    )
}
fn wallet(w: &Wallet) -> Value {
    json!({"balance":number(w.balance),"paid":number(w.paid),"paid_t":number(w.paid_t),"got":number(w.got),"got_t":number(w.got_t),"held":held(w)})
}
fn pid(p: PidRide) -> Value {
    let state = p.state.map(|state| match state {
        PidState::Ticket => "ticket",
        PidState::Grace => "grace",
        PidState::Dodging => "dodging",
        PidState::Checked => "checked",
    });
    json!({"state":state,"left":number(p.left),"on":p.on()})
}
fn clock(c: Clock) -> Value {
    let kind = match c.kind() {
        TimetableKind::Weekday => "weekday",
        TimetableKind::Saturday => "saturday",
        TimetableKind::Sunday => "sunday",
    };
    json!({"t":number(c.t),"linked_time":c.linked_time,"day":number(c.day()),"hour":number(c.hour()),"minute":number(c.minute()),"kind":kind,"night":c.night()})
}

#[test]
fn clock_matches_source_construction_and_transitions() {
    for case in fixture()["clock_cases"].as_array().unwrap() {
        let options = &case["params"];
        let mut c = Clock::new(
            ClockOptions {
                time: options["time"].as_str(),
                day: options["day"].as_str(),
                night: options.get("night").is_some(),
            },
            PragueTime {
                day: n(&case["now"]["day"]) as i32,
                seconds: n(&case["now"]["sec"]),
            },
        );
        for (i, step) in case["steps"].as_array().unwrap().iter().enumerate() {
            let op = &step["op"];
            match op["op"].as_str().unwrap() {
                "initial" => {}
                "advance" => c.advance(n(&op["value"])),
                "set_time" => c.set_time(n(&op["value"])),
                "assign" => c.t = n(&op["value"]),
                _ => unreachable!(),
            }
            compare(
                &clock(c),
                &step["state"],
                &format!("{} step {i}", case["name"]),
            );
        }
    }
}

#[test]
fn wallet_url_number_and_rounding_match_source() {
    let f = fixture();
    for case in f["constructors"].as_array().unwrap() {
        let raw = case["raw"].as_str();
        compare(
            &number(raw.map_or(0.0, money::number_from_string)),
            &case["number"],
            &format!("Number({raw:?})"),
        );
        compare(
            &wallet(&Wallet::from_money_param(raw)),
            &case["state"],
            &format!("Wallet({raw:?})"),
        );
    }
    for case in f["rounding"].as_array().unwrap() {
        compare(
            &number(money::js_round(n(&case["value"]))),
            &case["expected"],
            &format!("round({})", case["value"]),
        );
    }
}

#[test]
fn wallet_and_pid_match_source_operation_traces_and_callback_order() {
    for trace in fixture()["traces"].as_array().unwrap() {
        let mut w = Wallet::from_money_param(trace["raw"].as_str());
        let mut p = PidRide::default();
        for (i, step) in trace["steps"].as_array().unwrap().iter().enumerate() {
            let op = &step["op"];
            let mut events = Vec::new();
            let before = p;
            let callback = |w: &mut Wallet, e: MoneyEvent<'_>| {
                events.push(json!({"kind":if e.kind==MoneyKind::Spend {"spend"} else {"earn"},"what":e.what,"amount":number(e.amount),"state":wallet(w),"ride":pid(before)}));
                if let Some(v) = op["callback"].get("balance") {
                    w.balance = n(v);
                }
                if let Some(v) = op["callback"].get("held") {
                    w.set_held(ticket(v));
                }
            };
            let what = op["what"].as_str().unwrap_or("test");
            let result = match op["op"].as_str().unwrap() {
                "take" => number(w.take_with(n(&op["value"]), what, callback)),
                "give" => number(w.give_with(n(&op["value"]), what, callback)),
                "has" => json!(w.has(n(&op["value"]))),
                "left" => number(w.ticket_left(n(&op["value"]))),
                "has_ticket" => json!(w.has_ticket(n(&op["value"]))),
                "buy" => json!(w.buy_ticket_with(n(&op["value"]), kind(&op["kind"]), callback)),
                "pid_buy" => {
                    json!(p.buy_with(&mut w, n(&op["value"]), kind(&op["kind"]), callback))
                }
                "check" => json!(p.check(n(&op["chance"]), n(&op["roll"]))),
                "balance" => {
                    w.balance = n(&op["value"]);
                    Value::Null
                }
                "held" => {
                    w.set_held(ticket(&op["value"]));
                    Value::Null
                }
                "update" => {
                    w.update(n(&op["value"]));
                    Value::Null
                }
                "board" => {
                    p.board(&mut w, n(&op["value"]));
                    Value::Null
                }
                "pid_update" => {
                    p.update(n(&op["value"]));
                    Value::Null
                }
                "leave" => {
                    p.leave();
                    Value::Null
                }
                _ => unreachable!(),
            };
            compare(
                &json!({"result":result,"state":wallet(&w),"ride":pid(p),"events":events}),
                &json!({"result":step["result"],"state":step["state"],"ride":step["ride"],"events":step["events"]}),
                &format!("{} step {i} {op}", trace["name"]),
            );
        }
    }
}

#[test]
fn source_constants_and_resume_clamps_match() {
    let f = fixture();
    let kinds = money::TICKETS.map(|k| json!({"minutes":k.minutes,"price":k.price}));
    compare(
        &json!({"START_MONEY":money::START_MONEY,"TICKETS":kinds,"TICKET":kinds[1],"GRACE":money::GRACE,"FINE":money::FINE,"FINE_LATE":money::FINE_LATE,"CHECK_STOP":money::CHECK_STOP,"CHECK_METRO":money::CHECK_METRO,"DECIDE":money::DECIDE}),
        &f["constants"],
        "constants",
    );
    for case in f["resume_cases"].as_array().unwrap() {
        let input = &case["input"];
        let v =
            ResumeVitals::from_source(n(&input["money"]), n(&input["health"]), n(&input["heat"]));
        compare(
            &json!({"money":number(v.money),"health":number(v.health),"heat":number(v.heat)}),
            &case["expected"],
            "resume",
        );
    }
}
