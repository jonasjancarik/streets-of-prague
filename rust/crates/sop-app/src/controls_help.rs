//! Shared contextual keyboard labels; hosts keep their actual modal/input ownership.
use crate::persistence::preferences::Lang;
#[derive(Clone, Copy, Debug, PartialEq, Eq, serde::Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Mode {
    Foot,
    Car,
    Fire,
    Bike,
    Moto,
    Tram,
    TramDriver,
    Bus,
    Funicular,
    Ferry,
    Boat,
    TaxiBooking,
    Taxi,
    Helicopter,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq, serde::Serialize)]
pub struct Context {
    pub mode: Mode,
    pub lang: Lang,
    pub streaming: bool,
    pub photo: bool,
    pub jobs: bool,
    pub radio: bool,
}

impl Mode {
    pub fn title(self, lang: Lang) -> &'static str {
        let cs=lang==Lang::Cs;
        match (self,cs) {
            (Self::Foot,false)=>"On foot", (Self::Foot,true)=>"Pěšky",
            (Self::Car|Self::Fire,false)=>"Driving", (Self::Car|Self::Fire,true)=>"V autě",
            (Self::Bike,false)=>"Cycling", (Self::Bike,true)=>"Na kole",
            (Self::Moto,false)=>"Riding", (Self::Moto,true)=>"Na motorce",
            (Self::Tram,false)=>"Tram passenger", (Self::Tram,true)=>"Cestující tramvaje",
            (Self::TramDriver,false)=>"Driving the tram", (Self::TramDriver,true)=>"Řízení tramvaje",
            (Self::Bus,false)=>"Bus passenger", (Self::Bus,true)=>"Cestující autobusu",
            (Self::Funicular,false)=>"Funicular passenger", (Self::Funicular,true)=>"Cestující lanovky",
            (Self::Ferry,false)=>"Ferry passenger", (Self::Ferry,true)=>"Cestující přívozu",
            (Self::TaxiBooking,false)=>"Booking a taxi", (Self::TaxiBooking,true)=>"Objednání taxi",
            (Self::Taxi,false)=>"Taxi passenger", (Self::Taxi,true)=>"Cestující taxi",
            (Self::Helicopter,false)=>"Flying a helicopter", (Self::Helicopter,true)=>"Pilotování vrtulníku",
            (Self::Boat,false)=>"Pedal / swan boat", (Self::Boat,true)=>"Šlapadlo / labuť",
        }
    }
}

#[derive(Clone, Copy, serde::Serialize)]
pub struct Control {pub key:&'static str,pub label:&'static str,pub description:&'static str}
#[derive(serde::Serialize)]
pub struct Card {
    pub mode:Mode,
    pub title:&'static str,
    pub language:&'static str,
    pub close:&'static str,
    pub note:&'static str,
    pub keys:[Option<Control>;24],
}
/// The browser adapter supplies genuine ownership/view/capabilities. These are
/// only installed browser commands; the native panel retains its fuller rows.
pub fn browser_card(context:Context,street:bool,beacon:bool)->Card {
    let cs=context.lang==Lang::Cs;
    let t=|en,cz|if cs{cz}else{en};
    let mut keys=[None;24];let mut len=0;
    let mut add=|key,en,cz,description,description_cs|{
        keys[len]=Some(Control{key,label:t(en,cz),description:t(description,description_cs)});len+=1;
    };
    if context.mode==Mode::Foot {
        add("W","walk","vpřed","Walk forwards","Chůze vpřed");
        add("S","back","vzad","Walk backwards","Chůze vzad");
        add("A",if street{"step left"}else{"turn left"},if street{"vlevo"}else{"otočit vlevo"},if street{"Step left"}else{"Turn left"},if street{"Krok vlevo"}else{"Otočit vlevo"});
        add("D",if street{"step right"}else{"turn right"},if street{"vpravo"}else{"otočit vpravo"},if street{"Step right"}else{"Turn right"},if street{"Krok vpravo"}else{"Otočit vpravo"});
        add("Shift","run","běh","Hold to run","Držet pro běh");
        add("Space","jump","skok","Jump; press again in freefall to open the parachute","Skok; dalším stisknutím ve volném pádu otevřít padák");
    }else{
        add("W",if context.mode==Mode::Bike{"pedal"}else{"gas"},if context.mode==Mode::Bike{"šlapat"}else{"plyn"},"Accelerate; pedal on a bicycle","Zrychlit; na kole šlapat");
        add("S","brake","brzda","Brake; hold to reverse","Brzdit; držet pro couvání");
        add("A","left","vlevo","Steer left","Řídit vlevo");
        add("D","right","vpravo","Steer right","Řídit vpravo");
        add("Space","brake","brzda","Handbrake; brake on a bicycle or motorcycle","Ruční brzda; na kole nebo motorce brzdit");
        add("Q",if context.mode==Mode::Bike{"bell"}else{"horn"},if context.mode==Mode::Bike{"zvonek"}else{"klakson"},"Hold the horn; ring the bicycle bell","Držet klakson; zazvonit na kole");
        if context.radio&&matches!(context.mode,Mode::Car|Mode::Fire){add("R","radio","rádio","Next radio station, then off","Další stanice rádia, potom vypnout");}
        if beacon{add("X","lights","majáky","Cycle blue lights, siren and off","Přepínat majáky, sirénu a vypnutí");}
    }
    add("E","interact","použít","Enter, exit or interact with the nearby target","Nastoupit, vystoupit nebo použít blízký cíl");
    add("V","view","pohled","Switch third-person, first-person and overhead views","Přepínat třetí osobu, první osobu a pohled shora");
    if context.streaming{add("N","map","mapa","Open the map and choose a destination; F finds a place","Otevřít mapu a vybrat cíl; F hledá místo");}
    add("P","pause","pauza","Pause or resume play","Pozastavit nebo pokračovat");
    add("Esc","settings","nastavení","Open Settings; close the current panel","Otevřít nastavení; zavřít aktuální okno");
    add("M","sound","zvuk","Mute or enable sound","Vypnout nebo zapnout zvuk");
    add("F5","save","uložit","Save the current game","Uložit aktuální hru");
    add("F1","help","pomoc","Open or close keyboard help","Otevřít nebo zavřít ovládání klávesnicí");
    Card{mode:context.mode,title:context.mode.title(context.lang),language:if cs{"cs"}else{"en"},close:t("Close","Zavřít"),note:t("Drag with the right mouse button to look. The wheel zooms the overhead view.","Pravou myší otáčet pohled. Kolečkem přiblížit pohled shora."),keys}
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn installed_contexts_keep_bounded_localized_keys_and_real_view_semantics(){
        for lang in [Lang::En,Lang::Cs]{for mode in [Mode::Foot,Mode::Car,Mode::Bike,Mode::Moto]{
            let context=Context{mode,lang,streaming:true,photo:false,jobs:false,radio:true};
            let card=browser_card(context,true,false);
            assert_eq!(card.mode,mode);assert_eq!(card.title,mode.title(lang));
            assert!(card.keys.iter().flatten().count()<=24);
            assert!(card.keys.iter().flatten().all(|k|!k.label.is_empty()&&!k.description.is_empty()));
            assert_eq!(card.keys.iter().flatten().any(|k|k.key=="Q"),mode!=Mode::Foot);
            assert_eq!(card.keys.iter().flatten().any(|k|k.key=="R"),mode==Mode::Car);
            assert!(!card.keys.iter().flatten().any(|k|matches!(k.key,"T"|"J"|"F")),"uninstalled host commands stay absent");
        }}
        let context=Context{mode:Mode::Foot,lang:Lang::En,streaming:false,photo:false,jobs:false,radio:false};
        let top=browser_card(context,false,false);let street=browser_card(context,true,false);
        assert_eq!(top.keys.iter().flatten().find(|k|k.key=="A").unwrap().label,"turn left");
        assert_eq!(street.keys.iter().flatten().find(|k|k.key=="A").unwrap().label,"step left");
        assert!(!top.keys.iter().flatten().any(|k|k.key=="N"));
    }
}
