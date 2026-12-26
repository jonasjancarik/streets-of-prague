//! Source keyhelp's installed car beacon control. The caller supplies the
//! actual driving/body capability; ordinary cars and other modes add no hint.
pub(super) fn row(car:bool,beacon:bool,streaming:bool,cs:bool)->Option<&'static str>{
    if !car||!beacon{return None;}
    Some(match (streaming,cs){
        (true,false)=>"SHIFT LANE ASSIST    A / D TURN    X LIGHTS / SIREN / OFF",
        (true,true)=>"SHIFT ASISTENT    A / D ODBOČIT    X MAJÁKY / SIRÉNA / VYP",
        (false,false)=>"X BLUE LIGHTS / SIREN / OFF",
        (false,true)=>"X MAJÁKY / SIRÉNA / VYPNUTO",
    })
}
#[cfg(test)]
mod tests{
    #[test]
    fn actual_emergency_help_capability_keeps_both_languages_and_prepaid_rows_bounded(){
        for car in [false,true]{for beacon in [false,true]{for streaming in [false,true]{for cs in [false,true]{
            let row=super::row(car,beacon,streaming,cs);assert_eq!(row.is_some(),car&&beacon);
            if let Some(row)=row{assert!(row.chars().count()<=64);assert!(row.len()<=96);assert!(row.contains("X "));assert_eq!(row.contains("SHIFT"),streaming);assert!(row.contains(if cs{"VYP"}else{"OFF"}));}
        }}}}
    }
}
