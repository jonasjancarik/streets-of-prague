//! Short in-world explanations of the 15T membrane and physical controls.
//! Reuse a line of the existing driving card so the pointer never covers
//! adjacent keys. The printed Czech legends are independent of UI language.
use crate::native_passenger_hud::PassengerHud;
use sop_render::tram_service::cab::Button;

/// A stationary mouse often stays over Close for the entire next leg.
/// Restore passenger counts after a glance without changing hit testing.
#[derive(Default)]
pub(super) struct Hint {
    button: Option<Button>,
    since: f64,
}

impl Hint {
    pub fn show(&mut self, button: Option<Button>, clock: f64) -> Option<Button> {
        if self.button != button || clock < self.since {
            self.button = button;
            self.since = clock;
        }
        button.filter(|&b| b == Button::Grip || clock - self.since < 3.5)
    }
}

#[test]
fn the_parked_pointer_gives_the_card_back_to_the_driver() {
    let mut hint = Hint::default();
    let close = Some(Button::Close);
    assert_eq!(hint.show(close, 30.), close);
    assert_eq!(hint.show(close, 35.), None);
    assert_eq!(hint.show(Some(Button::Open), 36.), Some(Button::Open));
    assert_eq!(hint.show(None, 37.), None);
    assert_eq!(hint.show(close, 38.), close);
    assert_eq!(hint.show(close, 0.), close);
    assert_eq!(hint.show(Some(Button::Grip), 2.), Some(Button::Grip));
    assert_eq!(hint.show(Some(Button::Grip), 12.), Some(Button::Grip));
}

pub(super) fn caption(
    key: Button,
    hud: PassengerHud,
    kmh: f64,
    panel: Option<&sop_core::trams::t15::Panel>,
) -> &'static str {
    use Button::*;
    use sop_core::trams::t15::{Page, Supply};
    if let Some(p) = panel
        && p.page == Page::Drive
    {
        match key {
            Forty | Minus if p.supply != Supply::Standby => {
                return hud.text("Select Standby at rest", "V klidu přepněte na Zapnuto");
            }
            PageUp | PageDown if p.supply == Supply::Standby => {
                return hud.text("Select a motor pair", "Vybrat dvojici motorů");
            }
            Forty if p.drives.isolated() & (1 << p.drives.selected()) != 0 => {
                return hud.text("Reconnect motor pair", "Připojit dvojici motorů");
            }
            Forty => return hud.text("Isolate motor pair", "Odpojit dvojici motorů"),
            Minus if !p.drives.needs_hp() => {
                return hud.text(
                    "HP1 for 3–7 isolated pairs",
                    "HP1 pro 3 až 7 odpojených dvojic",
                );
            }
            Minus if p.drives.hp_enabled() => {
                return hud.text("Cancel restricted drive", "Zrušit havarijní pojezd");
            }
            Minus => return hud.text("Confirm restricted drive", "Potvrdit havarijní pojezd"),
            _ => {}
        }
    }
    if let Some(p) = panel
        && p.page == Page::Camera
    {
        match key {
            Plus if p.monitor_level == 0 => {
                return hud.text("Turn on CCTV", "Zapnout monitory kamer");
            }
            Plus => return hud.text("Brighten CCTV", "Zvýšit jas monitorů"),
            Minus if p.monitor_level <= 1 => {
                return hud.text("Turn off CCTV", "Vypnout monitory kamer");
            }
            Minus => return hud.text("Dim CCTV", "Snížit jas monitorů"),
            PageUp | PageDown => return hud.text("Select camera", "Vybrat kameru"),
            _ => {}
        }
    }
    let (a, b) = match key {
        Dim => ("Dim indicator lamps", "Ztlumit signálky"),
        Bright => ("Brighten indicator lamps", "Zesílit signálky"),
        Bell => ("Bell  Q", "Zvonek  Q"),
        Grip => (
            "Drag up / down or flick right",
            "Táhnout nahoru / dolů či doprava",
        ),
        Flash => ("Headlight flash", "Světelná houkačka"),
        Reset => ("Clear selection / return", "Zrušit volbu a vrátit se"),
        Open => ("Open all passenger doors", "Otevřít všechny dveře"),
        First => ("First passenger door", "První dveře pro cestující"),
        Close => ("Warn and close", "Výstraha a zavření dveří"),
        Emergency => (
            "Emergency brake / twist to reset",
            "Nouzová brzda a odjištění",
        ),
        Rescue => ("Rescue brake and bell", "Záchranná brzda se zvonkem"),
        Release => ("Release doors on request", "Uvolnit dveře na poptávku"),
        RailRelease => ("Hold 0.5 s for door requests", "Poptávka – podržet 0,5 s"),
        Automatic => ("Automatic door closing", "Dveřní automat"),
        Day => ("Day / night display", "Denní a noční displej"),
        Brightness => ("Screen backlight", "Jas displeje"),
        AutoBrightness => ("Automatic backlight", "Automatický jas displeje"),
        Test => ("Test indicator lamps", "Zkouška signálek"),
        Left => ("Select left mirror", "Vybrat levé zrcátko"),
        Right => ("Select right mirror", "Vybrat pravé zrcátko"),
        Up => ("Tilt mirror up", "Zrcátko nahoru"),
        Down => ("Tilt mirror down", "Zrcátko dolů"),
        West => ("Aim mirror left", "Zrcátko doleva"),
        East => ("Aim mirror right", "Zrcátko doprava"),
        Ten => ("Limit 10 km/h", "Omezení 10 km/h"),
        Fifteen => ("Limit 15 km/h", "Omezení 15 km/h"),
        Twenty => ("Limit 20 km/h", "Omezení 20 km/h"),
        Thirty => ("Limit 30 km/h", "Omezení 30 km/h"),
        Forty => ("Limit 40 km/h", "Omezení 40 km/h"),
        Fifty => ("Limit 50 km/h", "Omezení 50 km/h"),
        Plus if kmh > 5. => ("Raise limit by 5 km/h", "Zvýšit limit o 5 km/h"),
        Minus if kmh > 5. => ("Lower limit by 5 km/h", "Snížit limit o 5 km/h"),
        Plus => ("Automatic camera view", "Automatický pohled kamer"),
        Minus => ("Camera on LCD at rest", "Kamera na LCD při stání"),
        CameraLeft => ("Left CCTV monitor", "Levý monitor kamer"),
        CameraRight => ("Right CCTV monitor", "Pravý monitor kamer"),
        Hazard => ("Hazard lights", "Varovná světla"),
        Fog => ("Rear fog light", "Zadní mlhovka"),
        LightsOff => ("Exterior lights off", "Vypnout vnější světla"),
        Position => ("Position lights", "Poziční světla"),
        Dipped => ("Dipped headlights", "Tlumená světla"),
        Beam => ("High beams", "Dálková světla"),
        ShadeUp => ("Raise sunblind", "Zvednout sluneční clonu"),
        ShadeDown => ("Lower sunblind", "Spustit sluneční clonu"),
        Single => ("Single wipe", "Jednou setřít"),
        WiperOff => ("Park wiper", "Vypnout stěrač"),
        Intermittent => ("Intermittent wiper", "Cyklovač stěrače"),
        Slow => ("Slow wiper", "Pomalé stírání"),
        Fast => ("Fast wiper", "Rychlé stírání"),
        Wash => ("Windscreen washer", "Ostřikovač skla"),
        CabOff => ("Cab light off", "Zhasnout v kabině"),
        CabHalf => ("Half cab light", "Poloviční osvětlení kabiny"),
        CabFull => ("Full cab light", "Plné osvětlení kabiny"),
        CabReading => ("Aisle light", "Osvětlení uličky"),
        TurnLeft => ("Left indicator", "Levá směrovka"),
        TurnRight => ("Right indicator", "Pravá směrovka"),
        Sander => (
            "Sand / powered slip override",
            "Pískování a vypnutí skluzové ochrany",
        ),
        SandPedal => ("Sand pedal", "Pedál pískování"),
        BellPedal => ("Bell pedal", "Pedál zvonce"),
        RailOne => ("Rail brakes I", "Kolejnicové brzdy I"),
        RailTwo => ("Rail brakes II", "Kolejnicové brzdy II"),
        Announce | RailAnnounce | ApexAnnounce => ("Announce stop", "Hlášení zastávky"),
        ApexMenu | ApexStop => ("Upcoming stops", "Seznam zastávek"),
        ApexDestination => ("Destination sign", "Cílový transparent"),
        ApexDispatch => ("Dispatch / end call", "Dispečer / ukončit spojení"),
        ApexTraffic => ("Traffic dispatch", "Dopravní dispečer"),
        ApexVehicle => ("Vehicle dispatch", "Vlakový dispečer"),
        ApexOperations => ("Service control", "Provozní dispečer"),
        Distress => ("Priority call (simulation)", "Tíseň (simulace)"),
        ClimatePower => ("Cab air conditioning", "Klimatizace kabiny"),
        ClimateMode => (
            "Air / cool / heat / auto",
            "Větrání, chlazení, topení, auto",
        ),
        ClimateFan => ("Blower speed", "Otáčky ventilátoru"),
        ClimateVents => ("Vent direction", "Směr ofukování"),
        ClimateFresh => ("Fresh / recirculated air", "Vnější a vnitřní okruh"),
        ClimateDown => ("Lower temperature", "Snížit teplotu"),
        ClimateUp => ("Raise temperature", "Zvýšit teplotu"),
        SalonLamps => ("Emergency lighting", "Nouzové osvětlení salónu"),
        SalonAuto => ("Passenger ventilation", "Topení a větrání salónu"),
        CollectorUp => ("Raise pantograph", "Zvednout sběrač"),
        CollectorDown => ("Lower pantograph", "Stáhnout sběrač"),
        OisReset => ("Restart passenger display", "Restartovat OIS"),
        Functions => ("Display functions", "Funkce displeje"),
        PageUp => ("Previous item / camera", "Předchozí řádek / kamera"),
        PageDown => ("Next item / camera", "Další řádek / kamera"),
        Enter => (
            "Confirm / reset trip at rest",
            "Potvrdit / nulovat denní km",
        ),
        Trip => ("Trip distance", "Denní počítadlo km"),
        BatteryOn => ("Battery on · hold 5 s", "Zapnout baterii · držte 5 s"),
        BatteryOff => ("Battery off · controls off first", "Vypnout baterii · nejprve vypněte řízení"),
        SystemOff => ("Controls off", "Vypnout řízení"),
        Standby => ("Controls on", "Zapnout řízení"),
        Traction => ("Enable traction", "Zapnout trakci"),
        HeatGlass => ("Windscreen heater", "Topení čelního skla"),
        HeatMirrors => ("Mirror heaters", "Topení zrcátek"),
        HeatFoot => ("Footrest heater", "Topení podnožky"),
        FootUp => ("Raise footrest", "Zvednout podnožku"),
        FootDown => ("Lower footrest", "Snížit podnožku"),
        Intercom => ("Passenger intercom", "Interkom s cestujícími"),
        Armrest => ("Fold armrest", "Sklopit nebo zvednout opěrku"),
        SeatRaise => ("Raise seat", "Zvednout sedadlo"),
        SeatLower => ("Lower seat", "Snížit sedadlo"),
        CabDoorOpen => ("Open cab door", "Otevřít dveře kabiny"),
        CabDoorClose => ("Close cab door", "Zavřít dveře kabiny"),
        CabDoorToggle => ("Cab door at pillar", "Otevřít / zavřít dveře kabiny"),
        Volume => ("Display alert level", "Hlasitost displeje"),
        Help => ("Diagnostic help", "Nápověda při závadě"),
        PointCoast => ("Points 0 / coast", "Výhybka 0 a výběh"),
        PointThrow => ("Points I / switch request", "Výhybka I a přestavení"),
    };
    hud.text(a, b)
}
