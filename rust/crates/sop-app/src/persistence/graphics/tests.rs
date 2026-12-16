use super::*;
use super::auto::{Session,AutoTier};
use std::collections::BTreeMap;

#[derive(Default)]
struct Store {
    map: BTreeMap<String, String>,
    fail: bool,
    log: Vec<String>,
}

#[test]
fn source_auto_session_keeps_installed_filter_lamp_and_startup_images_without_saving_tiers(){
 let saved=store(&[("graphics","auto")]);let prefs=GraphicsPrefs::load(&saved);
 let high=Session::new(&prefs,Tier::High).unwrap();
 let lowest=high.at_auto_tier(Tier::Lowest).unwrap();
 let mut expected=Tier::Lowest.settings();expected.aniso=1.;expected.lamp_map=2048;
 assert_eq!(lowest.effective(),expected);assert!(!lowest.active_half_textures());
 assert!(saved.log.is_empty());assert_eq!(prefs.choice,Choice::Auto);
 // Auto started Low keeps Low's actual map/filter even after reaching Ultra.
 let low=Session::new(&prefs,Tier::Low).unwrap();let ultra=low.at_auto_tier(Tier::Ultra).unwrap();
 assert_eq!((ultra.effective().aniso,ultra.effective().lamp_map),(0.5,1024));
 assert!(!ultra.active_half_textures());assert_eq!(prefs.effective().unwrap(),Tier::High.settings()); // Existing hosts remain gated.
 // The live host admits only a genuine Source row; all ordinary canonical
 // readers and recovery then see that exact session, without a new saved key.
 let mut admitted=prefs.clone();admitted.admit_auto_session(lowest.effective(),false).unwrap();
 assert_eq!(admitted.effective().unwrap(),expected);assert_eq!(admitted.tier(),Tier::Lowest);assert!(!admitted.look());assert!(!admitted.drawn().glow);
 assert_eq!(Session::new(&admitted,Tier::High).unwrap().effective(),expected,"GPU/map recovery keeps the admitted session");
 assert_eq!(admitted.with_manual_choice(Choice::Custom).unwrap().custom(),Some(custom_from(Tier::Lowest).as_str()));
 let mut bad=expected;bad.view+=1.;assert!(admitted.admit_auto_session(bad,false).is_err());assert_eq!(admitted.effective().unwrap(),expected);assert!(saved.log.is_empty());
 let boundary=auto::Boundary{epoch:3,device:7,viewport:[960,640]};assert!(boundary.check(boundary,false).is_ok());assert!(boundary.check(boundary,true).is_err());
 for next in [auto::Boundary{epoch:4,..boundary},auto::Boundary{device:8,..boundary},auto::Boundary{viewport:[1280,720],..boundary},auto::Boundary{viewport:[0,640],..boundary}]{assert!(boundary.check(next,false).is_err());}
 let mut start=store(&[("graphics","lowest")]);let mut fixed=GraphicsPrefs::load(&start);let mut session=Session::new(&fixed,Tier::High).unwrap();
 assert!(session.active_half_textures());assert!(session.at_auto_tier(Tier::High).is_err());
 let auto=session.select(&fixed,Choice::Auto,Tier::Ultra).unwrap();
 assert!(start.log.is_empty());assert_eq!(auto.session().effective(),Tier::Lowest.settings());
 assert_eq!(auto.accept(&mut fixed,&mut session,&mut start),PersistenceOutcome::Stored);
 assert_eq!(start.log,["graphics=auto"]);assert!(Session::new(&fixed,Tier::High).unwrap().active_half_textures(),"recovery retains the actual process image choice");assert!(session.at_auto_tier(Tier::High).unwrap().active_half_textures());
 assert!(fixed.with_manual_choice(Choice::Auto).is_err()); // No live/UI Auto unlock.
 // Cold saved manual High has no implicit Auto/probe owner. Selecting Auto
 // preserves High and cannot write until the host's paid preparation accepts.
 let mut cold_store=store(&[("graphics","high")]);let mut cold=GraphicsPrefs::load(&cold_store);
 let mut session=Session::new(&cold,Tier::High).unwrap();assert!(!cold.has_auto_session());
 let selection=session.select(&cold,Choice::Auto,Tier::Ultra).unwrap();
 assert_eq!(selection.session().effective(),Tier::High.settings());
 assert_eq!(cold.choice,Choice::High);assert!(cold_store.log.is_empty());
 drop(selection);assert_eq!(GraphicsPrefs::load(&cold_store).choice,Choice::High,"preparation refusal keeps saved/manual owner");
 let selection=session.select(&cold,Choice::Auto,Tier::Ultra).unwrap();
 assert_eq!(selection.accept(&mut cold,&mut session,&mut cold_store),PersistenceOutcome::Stored);
 assert_eq!(cold_store.log,["graphics=auto"]);assert_eq!(cold.effective().unwrap(),Tier::High.settings());
}

#[test]
fn source_auto_selection_starts_custom_from_drawn_tier_preserves_opaque_and_writes_only_choice(){
 let mut saved=store(&[("graphics","auto")]);let mut prefs=GraphicsPrefs::load(&saved);
 let session=Session::new(&prefs,Tier::Low).unwrap();
 let custom=session.select(&prefs,Choice::Custom,Tier::Ultra).unwrap();
 assert_eq!(custom.session().effective().street,Street::from_source("low").unwrap());
 assert_eq!(custom.preferences().custom(),Some(custom_from(Tier::Low).as_str()));assert!(saved.log.is_empty());
 let mut current=session;assert_eq!(custom.accept(&mut prefs,&mut current,&mut saved),PersistenceOutcome::Stored);
 assert_eq!(saved.log,["graphics=custom"]);assert!(!saved.map.contains_key("graphicsCustom"));
 let mut opaque=store(&[("graphics","custom"),("graphicsCustom",r#"{"maxRatio":1.5,"future":{"keep":7}}"#)]);
 let mut prefs=GraphicsPrefs::load(&opaque);let original=prefs.custom().unwrap().to_owned();
 let mut current=Session::new(&prefs,Tier::High).unwrap();let mut policy=AutoTier::new(Tier::High,Tier::High);
 let auto=current.select(&prefs,Choice::Auto,policy.top()).unwrap();assert_eq!(auto.session().effective().tier,Tier::High);
 policy.enter(current.effective().tier,1000.);assert_eq!(policy.tier(),Tier::High);assert_eq!(policy.hold_until(),4000.);
 opaque.fail=true;assert_eq!(auto.accept(&mut prefs,&mut current,&mut opaque),PersistenceOutcome::Failed);
 assert_eq!(prefs.choice,Choice::Auto);assert_eq!(current.choice(),Choice::Auto);assert_eq!(prefs.custom(),Some(original.as_str()));assert!(opaque.log.is_empty());
 assert_eq!(member(prefs.custom().unwrap(),"future"),r#"{"keep":7}"#);
 let manual=current.select(&prefs,Choice::Medium,Tier::High).unwrap();assert_eq!(manual.session().effective(),Tier::Medium.settings());
 assert_eq!(manual.preferences().custom(),Some(original.as_str()));
 let mut mismatch=prefs.clone();mismatch.choice=Choice::Low;assert!(current.select(&mismatch,Choice::High,Tier::High).is_err());
}
impl Storage for Store {
    type Error = ();
    fn length(&self) -> Result<usize, ()> {
        Ok(self.map.len())
    }
    fn key(&self, i: usize) -> Result<Option<String>, ()> {
        Ok(self.map.keys().nth(i).cloned())
    }
    fn get_item(&self, key: &str) -> Result<Option<String>, ()> {
        Ok(self.map.get(key).cloned())
    }
    fn set_item(&mut self, key: &str, value: &str) -> Result<(), ()> {
        if self.fail {
            return Err(());
        }
        self.log.push(format!("{key}={value}"));
        self.map.insert(key.into(), value.into());
        Ok(())
    }
    fn remove_item(&mut self, key: &str) -> Result<(), ()> {
        self.map.remove(key);
        Ok(())
    }
}
#[test]
fn overhead_uses_custom_only_and_leaves_the_street_tier_intact(){
    let mut saved=store(&[("graphics","high")]);
    let mut g=GraphicsPrefs::load(&saved);
    assert!(!g.above());
    let base=g.effective().unwrap().street;
    g.edit_above(true,&mut saved);
    let loaded=GraphicsPrefs::load(&saved);
    assert!(loaded.above());
    assert_eq!(loaded.effective().unwrap().street,base);
    for (radius,reach) in [(42.49,40.),(42.5,45.),(139.,140.),(350.,140.)]{
        let q=base.overhead(radius);
        assert_eq!((q.car_reach,q.avatar_reach,q.castings),(reach,reach,reach));
        assert_eq!(q.close_facades().unwrap().reach,reach.max(base.wall_reach));
        assert_eq!((q.avatars,q.walls,q.few_reach),(base.avatars,base.walls,base.few_reach));
    }
    assert!(!loaded.with_above(false).above());
    assert!(loaded.above());
}
fn store(pairs: &[(&str, &str)]) -> Store {
    Store {
        map: pairs
            .iter()
            .map(|(k, v)| ((*k).into(), (*v).into()))
            .collect(),
        ..Default::default()
    }
}
fn member(custom: &str, key: &str) -> String {
    object(custom).unwrap().get(key).unwrap().get().to_owned()
}

#[test]
fn manual_source_presets_keep_custom_opaque_and_defer_all_writes_until_acceptance(){
    let raw=r#"{"future":{"keep":7},"post":false,"crowd":0.6}"#;
    let mut store=store(&[("graphics","high"),("graphicsCustom",raw)]);
    let mut prefs=GraphicsPrefs::load(&store);let custom=prefs.custom().unwrap().to_owned();
    for (choice,tier)in [(Choice::Ultra,Tier::Ultra),(Choice::High,Tier::High),(Choice::Medium,Tier::Medium),(Choice::Low,Tier::Low),(Choice::Lowest,Tier::Lowest)]{
        let before=prefs.clone();let writes=store.log.len();let wanted=prefs.with_manual_choice(choice).unwrap();
        assert_eq!(wanted.effective().unwrap(),tier.settings());assert_eq!(prefs,before);assert_eq!(store.log.len(),writes,"candidate/refusal writes nothing");
        assert_eq!(prefs.edit_manual_choice(choice,&mut store),PersistenceOutcome::Stored);assert_eq!(store.log.len(),writes+1);
        assert_eq!(store.map["graphicsCustom"],raw);assert_eq!(prefs.custom(),Some(custom.as_str()));
    }
    let wanted=prefs.with_manual_choice(Choice::Custom).unwrap();assert_eq!(wanted.custom(),Some(custom.as_str()));assert_eq!(member(wanted.custom().unwrap(),"future"),r#"{"keep":7}"#);
    let before=prefs.clone();let writes=store.log.len();assert!(prefs.with_manual_choice(Choice::Auto).is_err());assert_eq!(prefs.edit_manual_choice(Choice::Auto,&mut store),PersistenceOutcome::Failed);assert_eq!(prefs,before);assert_eq!(store.log.len(),writes);
    let mut fresh=GraphicsPrefs::default().with_manual_choice(Choice::Medium).unwrap();
    let custom=fresh.with_manual_choice(Choice::Custom).unwrap();let e=custom.effective().unwrap();let mut expected=Tier::Medium.settings();expected.tier=Tier::Ultra;assert_eq!(e,expected,"first Custom starts from what was really drawn");
    assert_eq!(fresh.edit_manual_choice(Choice::Custom,&mut Store::default()),PersistenceOutcome::Stored);
}

#[test]
fn manual_quality_publication_rejects_cancel_resize_map_device_or_resume_before_saving(){
    let mut store=store(&[("graphics","high"),("graphicsCustom",r#"{"future":{"keep":7},"post":false}"#)]);
    let mut prefs=GraphicsPrefs::load(&store);let accepted=prefs.clone();
    let wanted=prefs.with_manual_choice(Choice::Ultra).unwrap();
    let stamp=ManualBoundary{epoch:3,device:7,viewport:[960,640]};
    for (current,paused,cancelled) in [(stamp,true,true),(stamp,false,false),
        (ManualBoundary{epoch:4,..stamp},true,false),(ManualBoundary{device:8,..stamp},true,false),
        (ManualBoundary{viewport:[1280,720],..stamp},true,false)]{
        assert!(stamp.check(current,paused,cancelled).is_err());
        assert_eq!(prefs,accepted);assert!(store.log.is_empty());
        assert_eq!(GraphicsPrefs::load(&store),accepted,"save/recovery still reads the accepted complete choice");
    }
    stamp.check(stamp,true,false).unwrap();
    assert_eq!(prefs.accept_manual_choice(wanted,&mut store),PersistenceOutcome::Stored);
    assert_eq!(prefs.choice,Choice::Ultra);assert_eq!(GraphicsPrefs::load(&store).choice,Choice::Ultra);
    assert_eq!(store.log,["graphics=ultra"]);
    let wanted=prefs.with_manual_choice(Choice::Custom).unwrap();store.fail=true;
    assert_eq!(prefs.accept_manual_choice(wanted,&mut store),PersistenceOutcome::Failed);
    assert_eq!(prefs.choice,Choice::Custom,"Source memory-first caught write; GPU choice remains accepted");
    assert_eq!(GraphicsPrefs::load(&store).choice,Choice::Ultra,"disk failure is truthful, not a fictional saved value");
    assert_eq!(member(prefs.custom().unwrap(),"future"),r#"{"keep":7}"#);
}

/// JSON.stringify(customFrom(t)) in graphics.ts, written out by hand from
/// TIERS/extras/STREET_TIERS.groundFine.
#[test]
fn custom_from_is_source_json_stringify() {
    for (street,wood) in [("lowest",0.5),("low",0.5),("medium",0.75),("high",1.),("ultra",1.),("max",1.)] {
        let raw=format!(r#"{{"street":"{street}","future":{{"keep":7}}}}"#);
        let stored=store(&[("graphics","custom"),("graphicsCustom",&raw)]);
        let p=GraphicsPrefs::load(&stored);assert_eq!(p.effective().unwrap().street.tree_wood,wood);
        assert_eq!(member(p.custom().unwrap(),"future"),r#"{"keep":7}"#);assert!(stored.log.is_empty());
    }
    assert_eq!(
        custom_from(Tier::Ultra),
        r#"{"look":true,"maxRatio":2,"samples":4,"shadowSize":4096,"shadowBlur":2,"sunEveryFrame":false,"roofs":true,"clutter":true,"crowd":1,"traffic":1,"cars":3,"lights":true,"lampMap":2048,"people":"full","view":500,"aniso":2,"textures":"full","post":true,"ao":0,"probe":true,"canopy":true,"streetDetail":true,"closeRelief":true,"softShadows":true,"street":"ultra","ground":2,"above":false}"#
    );
    assert_eq!(
        custom_from(Tier::High),
        r#"{"look":true,"maxRatio":2,"samples":4,"shadowSize":2048,"shadowBlur":1,"sunEveryFrame":false,"roofs":true,"clutter":true,"crowd":1,"traffic":1,"cars":2,"lights":true,"lampMap":2048,"people":"full","view":400,"aniso":1,"textures":"full","post":true,"ao":0,"probe":false,"canopy":true,"streetDetail":true,"closeRelief":true,"softShadows":false,"street":"high","ground":2,"above":false}"#
    );
    assert_eq!(
        custom_from(Tier::Medium),
        r#"{"look":true,"maxRatio":1.5,"samples":0,"shadowSize":2048,"shadowBlur":1,"sunEveryFrame":false,"roofs":true,"clutter":false,"crowd":0.75,"traffic":1,"cars":1,"lights":false,"lampMap":1024,"people":"full","view":400,"aniso":1,"textures":"full","post":false,"ao":0,"probe":false,"canopy":false,"streetDetail":true,"closeRelief":false,"softShadows":false,"street":"medium","ground":2,"above":false}"#
    );
    assert_eq!(
        custom_from(Tier::Lowest),
        r#"{"look":false,"maxRatio":0.75,"samples":0,"shadowSize":512,"shadowBlur":1,"sunEveryFrame":false,"roofs":false,"clutter":false,"crowd":0.25,"traffic":0.5,"cars":0,"lights":false,"lampMap":1024,"people":"simple","view":250,"aniso":0,"textures":"half","post":false,"ao":0,"probe":false,"canopy":false,"streetDetail":false,"closeRelief":false,"softShadows":false,"street":"lowest","ground":4,"above":false}"#
    );
    for tier in [
        Tier::Lowest,
        Tier::Low,
        Tier::Medium,
        Tier::High,
        Tier::Ultra,
    ] {
        let c = custom_from(tier);
        assert!(serde_json::from_str::<serde_json::Value>(&c).is_ok(), "{c}");
        assert_eq!(
            custom_drawn(&c),
            Drawn {
                glow: tier.glow(),
                ao: 0
            }
        );
    }
}

#[test]
fn source_defaults_and_stored_levels() {
    let p = GraphicsPrefs::load(&Store::default());
    assert_eq!(p, GraphicsPrefs::default());
    assert_eq!((p.choice, p.tier()), (Choice::Auto, Tier::High));
    assert_eq!(p.drawn(), Drawn { glow: true, ao: 0 });
    assert_eq!(p.reflections, Reflections::Lights);
    assert!(p.water());
    assert_eq!(p.custom(), None);
    for (stored, glow) in [
        ("ultra", true),
        ("high", true),
        ("medium", false),
        ("low", false),
        ("lowest", false),
    ] {
        let p = GraphicsPrefs::load(&store(&[("graphics", stored)]));
        assert_eq!(p.drawn(), Drawn { glow, ao: 0 }, "{stored}");
        assert_eq!(p.water(), stored != "lowest");
    }
    // Unknown values read as Source's defaults and are never rewritten by a read.
    let odd = store(&[
        ("graphics", "epic"),
        ("reflections", "shiny"),
        ("water", ""),
    ]);
    let p = GraphicsPrefs::load(&odd);
    assert_eq!(
        (p.choice, p.reflections, p.water),
        (Choice::Auto, Reflections::Lights, None)
    );
    assert!(odd.log.is_empty());
    // `if (w) waterChoice = w === 'on'`.
    assert_eq!(
        GraphicsPrefs::load(&store(&[("water", "on")])).water,
        Some(true)
    );
    assert_eq!(
        GraphicsPrefs::load(&store(&[("water", "off")])).water,
        Some(false)
    );
    assert_eq!(
        GraphicsPrefs::load(&store(&[("water", "x")])).water,
        Some(false)
    );
    for r in REFLECTIONS {
        assert_eq!(
            GraphicsPrefs::load(&store(&[("reflections", r.as_str())])).reflections,
            r
        );
    }
    // Custom chosen with nothing (or nothing usable) saved starts at Ultra.
    for saved in [None, Some("null"), Some("[1]"), Some("{bad"), Some("3")] {
        let mut pairs = vec![("graphics", "custom")];
        if let Some(s) = saved {
            pairs.push(("graphicsCustom", s));
        }
        let p = GraphicsPrefs::load(&store(&pairs));
        assert_eq!(
            p.custom(),
            Some(custom_from(Tier::Ultra).as_str()),
            "{saved:?}"
        );
        assert_eq!(p.drawn(), Drawn { glow: true, ao: 0 });
    }
}

#[test]
fn saved_custom_is_merged_over_ultra_like_load_custom() {
    let saved = r#"{"ao":2,"street":"bogus","extra":{"keep":[1,2]},"maxRatio":1.0}"#;
    let p = GraphicsPrefs::load(&store(&[("graphics", "custom"), ("graphicsCustom", saved)]));
    let c = p.custom().unwrap();
    assert_eq!(member(c, "ao"), "2");
    assert_eq!(
        member(c, "street"),
        "\"ultra\"",
        "a street that isn't a STREET_TIERS key"
    );
    assert_eq!(
        member(c, "extra"),
        r#"{"keep":[1,2]}"#,
        "unknown member kept"
    );
    assert_eq!(member(c, "post"), "true", "missing from the save: Ultra's");
    assert!(
        c.starts_with(r#"{"look":true,"maxRatio":1.0,"#),
        "Ultra's order, saved values in place: {c}"
    );
    assert!(
        c.ends_with(r#""above":false,"extra":{"keep":[1,2]}}"#),
        "new keys after: {c}"
    );
    assert_eq!(p.drawn(), Drawn { glow: true, ao: 2 });
    let kept = GraphicsPrefs::load(&store(&[
        ("graphics", "custom"),
        ("graphicsCustom", r#"{"street":"max"}"#),
    ]));
    assert_eq!(member(kept.custom().unwrap(), "street"), "\"max\"");
    // POST.value = own.post ? 1 : 0; POST.aoValue = Math.min(3, Number(own.ao) || 0).
    for (post, glow) in [
        ("false", false),
        ("0", false),
        ("\"\"", false),
        ("null", false),
        ("\"x\"", true),
        ("1", true),
        ("{}", true),
    ] {
        let custom = format!(r#"{{"post":{post}}}"#);
        let p = GraphicsPrefs::load(&store(&[
            ("graphics", "custom"),
            ("graphicsCustom", &custom),
        ]));
        assert_eq!(p.drawn().glow, glow, "post {post}");
    }
    for (ao, level) in [
        ("true", 1),
        ("false", 0),
        ("\"3\"", 3),
        ("\" 2 \"", 2),
        ("7", 3),
        ("-1", 0),
        ("0.4", 1),
        ("2.5", 3),
        ("\"x\"", 0),
        ("null", 0),
        ("[]", 0),
    ] {
        let custom = format!(r#"{{"ao":{ao}}}"#);
        let p = GraphicsPrefs::load(&store(&[
            ("graphics", "custom"),
            ("graphicsCustom", &custom),
        ]));
        assert_eq!(p.drawn().ao, level, "ao {ao}");
    }
    // A saved Custom is kept while another level is chosen, but not drawn.
    let p = GraphicsPrefs::load(&store(&[
        ("graphics", "high"),
        ("graphicsCustom", r#"{"ao":3,"post":false}"#),
    ]));
    assert_eq!(p.drawn(), Drawn { glow: true, ao: 0 });
}

#[test]
fn set_custom_chooses_custom_from_the_level_drawn_then_writes_it() {
    // Auto (High here) -> Custom from customFrom('high'), the change applied.
    let mut s = Store::default();
    let mut p = GraphicsPrefs::load(&s);
    let preview = p.with_custom(CustomEdit {
        ao: Some(2),
        post: None,
    });
    assert!(s.log.is_empty(), "a preview never writes");
    assert_eq!(preview.drawn(), Drawn { glow: true, ao: 2 });
    assert_eq!(
        p.edit_custom(
            CustomEdit {
                ao: Some(2),
                post: None
            },
            &mut s
        ),
        PersistenceOutcome::Stored
    );
    assert_eq!(p, preview);
    let expected = custom_from(Tier::High).replace(r#""ao":0"#, r#""ao":2"#);
    assert_eq!(
        s.log,
        vec![
            "graphics=custom".to_owned(),
            format!("graphicsCustom={expected}")
        ]
    );
    assert_eq!(GraphicsPrefs::load(&s), p, "reloads as the same preference");
    // Already Custom: only graphicsCustom is written.
    s.log.clear();
    p.edit_custom(
        CustomEdit {
            post: Some(false),
            ao: None,
        },
        &mut s,
    );
    assert_eq!(s.log.len(), 1);
    assert!(s.log[0].starts_with("graphicsCustom=") && s.log[0].contains(r#""post":false,"ao":2"#));
    assert_eq!(p.drawn(), Drawn { glow: false, ao: 2 });
    assert_eq!(GraphicsPrefs::load(&s), p);
    // From Medium the first Custom is Medium's.
    let mut s = store(&[("graphics", "medium")]);
    let mut p = GraphicsPrefs::load(&s);
    p.edit_custom(
        CustomEdit {
            ao: Some(1),
            post: None,
        },
        &mut s,
    );
    assert_eq!(member(p.custom().unwrap(), "street"), "\"medium\"");
    assert_eq!(p.drawn(), Drawn { glow: false, ao: 1 });
}

#[test]
fn set_custom_keeps_an_earlier_custom_and_its_unknown_members() {
    let saved = r#"{"ao":3,"post":false,"future":"x","crowd":1.50}"#;
    let mut s = store(&[("graphics", "high"), ("graphicsCustom", saved)]);
    let mut p = GraphicsPrefs::load(&s);
    // set('custom') keeps the custom it has: AO 3 comes back with the switch.
    assert_eq!(
        p.with_custom(CustomEdit {
            post: Some(true),
            ao: None
        })
        .drawn(),
        Drawn { glow: true, ao: 3 }
    );
    p.edit_custom(
        CustomEdit {
            post: Some(true),
            ao: None,
        },
        &mut s,
    );
    let written = s.map["graphicsCustom"].clone();
    assert_eq!(member(&written, "future"), "\"x\"");
    assert_eq!(member(&written, "crowd"), "1.5", "JSON.stringify's number");
    assert_eq!(s.map["graphics"], "custom");
    // Caught failures: memory has changed, the outcome says the write failed.
    let mut failing = Store {
        fail: true,
        ..Store::default()
    };
    let mut p = GraphicsPrefs::load(&failing);
    assert_eq!(
        p.edit_custom(
            CustomEdit {
                post: Some(false),
                ao: None
            },
            &mut failing
        ),
        PersistenceOutcome::Failed
    );
    assert_eq!((p.choice, p.drawn().glow), (Choice::Custom, false));
    assert_eq!(
        p.set_reflections(Reflections::Mirror, &mut failing),
        PersistenceOutcome::Failed
    );
    assert_eq!(p.reflections, Reflections::Mirror);
}

#[test]
fn reflections_write_source_ids() {
    let mut s = Store::default();
    let mut p = GraphicsPrefs::load(&s);
    for r in REFLECTIONS {
        assert_eq!(p.set_reflections(r, &mut s), PersistenceOutcome::Stored);
        assert_eq!(s.map["reflections"], r.as_str());
        assert_eq!(GraphicsPrefs::load(&s).reflections, r);
    }
}

#[test]
fn exact_source_tier_inputs_and_water_write_keep_independent_opaque_custom(){
    for (tier,size,cars,lamp,ground,look) in [(Tier::Lowest,512,0,1024,4.,false),(Tier::Low,1024,1,1024,4.,true),(Tier::Medium,2048,1,1024,2.,true),(Tier::High,2048,2,2048,2.,true),(Tier::Ultra,4096,3,2048,2.,true)]{
        let e=tier.settings();assert_eq!((e.shadow_size,e.cars,e.lamp_map,e.ground_fine,e.look),(size,cars,lamp,ground,look));
        assert_eq!(e.ground_flat,8.);assert_eq!(e.soft_shadows,tier==Tier::Ultra);
    }
    let mut s=store(&[("graphics","custom"),("graphicsCustom",r#"{"look":false,"privateFuture":{"x":7},"post":true}"#)]);
    let before=s.map["graphicsCustom"].clone();let mut p=GraphicsPrefs::load(&s);
    assert!(!p.look());assert!(!p.water_effective());
    assert_eq!(p.set_water(true,&mut s),PersistenceOutcome::Stored);
    assert!(p.water());assert!(!p.water_effective());assert_eq!(s.map["water"],"on");assert_eq!(s.map["graphicsCustom"],before);
    s.fail=true;assert_eq!(p.set_water(false,&mut s),PersistenceOutcome::Failed);assert!(!p.water());assert_eq!(s.map["water"],"on");
    s.fail=false;let untouched=p.clone();let preview=p.with_look(true);assert!(preview.look());assert!(!p.look());assert!(!preview.water_effective());
    let mut expected=untouched.effective().unwrap();expected.look=true;assert_eq!(preview.effective().unwrap(),expected);
    assert_eq!(p.edit_look(true,&mut s),PersistenceOutcome::Stored);assert_eq!(member(p.custom().unwrap(),"privateFuture"),r#"{"x":7}"#);assert_eq!(s.map["water"],"on");
    assert!(GraphicsPrefs::load(&s).look());assert!(GraphicsPrefs::load(&s).water_effective());
}

#[test]
fn shadow_custom_preview_is_read_only_and_commit_keeps_opaque_source_members() {
    let mut saved=store(&[("graphics","high"),("graphicsCustom",r#"{"future":{"keep":7},"street":"high"}"#)]);
    let mut prefs=GraphicsPrefs::load(&saved);
    let preview=prefs.with_shadow(ShadowEdit::SunSize(1024));
    assert!(saved.log.is_empty());assert_eq!(prefs.choice,Choice::High);
    assert_eq!(preview.effective().unwrap().shadow_size,1024);
    assert_eq!(prefs.edit_shadow(ShadowEdit::SunSize(1024),&mut saved),PersistenceOutcome::Stored);
    assert!(saved.log[0].starts_with("graphics=custom"));assert!(saved.log[1].starts_with("graphicsCustom="));
    assert_eq!(member(prefs.custom().unwrap(),"future"),r#"{"keep":7}"#);
    saved.fail=true;
    assert_eq!(prefs.edit_shadow(ShadowEdit::EveryFrame(true),&mut saved),PersistenceOutcome::Failed);
    assert!(prefs.effective().unwrap().sun_every_frame);
}

#[test]
fn close_relief_uses_source_custom_key_and_preserves_every_other_member(){
    let mut saved=store(&[("graphics","high")]);let mut prefs=GraphicsPrefs::load(&saved);
    let old=prefs.effective().unwrap();let next=prefs.with_close_relief(false);
    assert!(saved.log.is_empty());let mut expected=old;expected.tier=Tier::Ultra;expected.close_relief=false;
    assert_eq!(next.effective().unwrap(),expected);
    assert_eq!(prefs.edit_close_relief(false,&mut saved),PersistenceOutcome::Stored);
    assert_eq!(member(prefs.custom().unwrap(),"closeRelief"),"false");
    assert_eq!(saved.log.len(),2);assert!(saved.log[0].starts_with("graphics=custom"));
}

#[test]
fn street_detail_uses_the_real_source_custom_key_without_other_quality_changes(){
 let mut saved=store(&[("graphics","high")]);let mut prefs=GraphicsPrefs::load(&saved);let old=prefs.effective().unwrap();let next=prefs.with_street_detail(false);assert!(saved.log.is_empty());let mut expected=old;expected.tier=Tier::Ultra;expected.street_detail=false;assert_eq!(next.effective().unwrap(),expected);assert_eq!(prefs.edit_street_detail(false,&mut saved),PersistenceOutcome::Stored);assert_eq!(member(prefs.custom().unwrap(),"streetDetail"),"false");assert_eq!(saved.log.len(),2);
}

#[test]
fn ground_spacing_preview_and_commit_preserve_source_members_and_flat_policy(){
    let mut saved=store(&[("graphics","high")]);let mut prefs=GraphicsPrefs::load(&saved);
    let old=prefs.effective().unwrap();let next=prefs.with_ground_fine(4);
    assert!(saved.log.is_empty());assert_eq!(prefs.effective().unwrap(),old);
    let mut expected=old;expected.tier=Tier::Ultra;expected.ground_fine=4.;
    assert_eq!(next.effective().unwrap(),expected);
    assert_eq!(next.effective().unwrap().ground_flat,8.);
    assert_eq!(prefs.edit_ground_fine(4,&mut saved),PersistenceOutcome::Stored);
    assert_eq!(member(prefs.custom().unwrap(),"ground"),"4");
    assert_eq!(saved.log.len(),2);assert!(saved.log[0].starts_with("graphics=custom"));
    let mut o=object(prefs.custom().unwrap()).unwrap();o.set("future",raw(r#"{"keep":[1,2]}"#)).unwrap();
    saved.map.insert("graphicsCustom".into(),o.encode());prefs=GraphicsPrefs::load(&saved);
    assert_eq!(prefs.edit_ground_fine(2,&mut saved),PersistenceOutcome::Stored);
    assert_eq!(member(prefs.custom().unwrap(),"future"),r#"{"keep":[1,2]}"#);
    assert_eq!(prefs.edit_ground_fine(1,&mut saved),PersistenceOutcome::Stored);
    assert_eq!(member(prefs.custom().unwrap(),"ground"),"1");
    assert_eq!(prefs.effective().unwrap().ground_flat,8.);
    assert_eq!(member(prefs.custom().unwrap(),"future"),r#"{"keep":[1,2]}"#);
    let loaded=GraphicsPrefs::load(&saved);assert_eq!(loaded.effective().unwrap().ground_fine,1.);
    assert_eq!(GROUND_FINE_CHIPS,[4,2,1]);
    let before=prefs.clone();let writes=saved.log.len();
    assert_eq!(prefs.edit_ground_fine(3,&mut saved),PersistenceOutcome::Failed);
    assert_eq!(prefs,before);assert_eq!(saved.log.len(),writes);
}

#[test]
fn roof_source_preview_and_commit_preserve_other_consumers_and_opaque_fields(){
 let mut saved=store(&[("graphics","high")]);let mut prefs=GraphicsPrefs::load(&saved);let old=prefs.effective().unwrap();
 let next=prefs.with_roof(RoofEdit::Detail(false));assert!(saved.log.is_empty());assert_eq!(prefs.effective().unwrap(),old);let mut expected=old;expected.tier=Tier::Ultra;expected.roofs=false;assert_eq!(next.effective().unwrap(),expected);
 assert_eq!(prefs.edit_roof(RoofEdit::Detail(false),&mut saved),PersistenceOutcome::Stored);assert_eq!(member(prefs.custom().unwrap(),"roofs"),"false");
 let mut o=object(prefs.custom().unwrap()).unwrap();o.set("future",raw(r#"{"keep":[1,2]}"#)).unwrap();saved.map.insert("graphicsCustom".into(),o.encode());prefs=GraphicsPrefs::load(&saved);
 assert_eq!(prefs.edit_roof(RoofEdit::Clutter(false),&mut saved),PersistenceOutcome::Stored);assert_eq!(member(prefs.custom().unwrap(),"clutter"),"false");assert_eq!(member(prefs.custom().unwrap(),"future"),r#"{"keep":[1,2]}"#);
 let before=prefs.effective().unwrap();let preview=prefs.with_canopy(false);let mut expected=before;expected.canopy=false;assert_eq!(preview.effective().unwrap(),expected);assert_eq!(prefs.effective().unwrap(),before);
 assert_eq!(prefs.edit_canopy(false,&mut saved),PersistenceOutcome::Stored);assert_eq!(member(prefs.custom().unwrap(),"future"),r#"{"keep":[1,2]}"#);assert!(!GraphicsPrefs::load(&saved).effective().unwrap().canopy);
 let before=prefs.effective().unwrap();let next=prefs.with_light_fx(false);let mut expected=before;expected.lights=false;assert_eq!(next.effective().unwrap(),expected);assert_eq!(prefs.effective().unwrap(),before);assert_eq!(prefs.edit_light_fx(false,&mut saved),PersistenceOutcome::Stored);assert_eq!(member(prefs.custom().unwrap(),"future"),r#"{"keep":[1,2]}"#);assert!(!GraphicsPrefs::load(&saved).effective().unwrap().lights);
 let loaded=GraphicsPrefs::load(&saved);assert!(!loaded.effective().unwrap().roofs&&!loaded.effective().unwrap().clutter);assert_eq!(loaded.effective().unwrap().ground_flat,8.);
}

#[test]
fn filtering_chips_keep_opaque_source_members_and_write_only_canonical_aniso(){
    let mut saved=store(&[("graphics","high")]);let mut custom=object(&custom_from(Tier::High)).unwrap();custom.set("future",raw(r#"{"keep":7}"#)).unwrap();saved.map.insert("graphicsCustom".into(),custom.encode());let mut prefs=GraphicsPrefs::load(&saved);
    let original=prefs.effective().unwrap();let next=prefs.with_filtering(1).unwrap();assert!(saved.log.is_empty());assert_eq!(prefs.effective().unwrap(),original);
    let mut expected=original;expected.tier=Tier::Ultra;expected.aniso=0.5;assert_eq!(next.effective().unwrap(),expected);
    for (chip,scale)in FILTERING_CHIPS.into_iter().enumerate(){assert_eq!(prefs.edit_filtering(chip as u8,&mut saved),PersistenceOutcome::Stored);assert_eq!(prefs.effective().unwrap().aniso,scale);assert_eq!(GraphicsPrefs::load(&saved).effective().unwrap(),prefs.effective().unwrap());assert_eq!(member(prefs.custom().unwrap(),"future"),r#"{"keep":7}"#);}
    let before=prefs.custom().unwrap().to_owned();let writes=saved.log.len();assert!(prefs.with_filtering(5).is_err());assert_eq!(prefs.edit_filtering(5,&mut saved),PersistenceOutcome::Failed);assert_eq!(prefs.custom(),Some(before.as_str()));assert_eq!(saved.log.len(),writes);
    saved.fail=true;assert_eq!(prefs.edit_filtering(2,&mut saved),PersistenceOutcome::Failed);assert_eq!(prefs.effective().unwrap().aniso,1.);assert_eq!(member(prefs.custom().unwrap(),"future"),r#"{"keep":7}"#);
}

#[test]
fn sharpness_chips_keep_opaque_source_members_and_only_canonical_max_ratio(){
 let mut saved=store(&[("graphics","high")]);let mut custom=object(&custom_from(Tier::High)).unwrap();custom.set("future",raw(r#"{"keep":7}"#)).unwrap();saved.map.insert("graphicsCustom".into(),custom.encode());let mut prefs=GraphicsPrefs::load(&saved);
 let original=prefs.effective().unwrap();let next=prefs.with_sharpness(0).unwrap();assert!(saved.log.is_empty());assert_eq!(prefs.effective().unwrap(),original);let mut expected=original;expected.tier=Tier::Ultra;expected.max_ratio=0.75;assert_eq!(next.effective().unwrap(),expected);
 for(chip,ratio)in SHARPNESS_CHIPS.into_iter().enumerate(){assert_eq!(prefs.edit_sharpness(chip as u8,&mut saved),PersistenceOutcome::Stored);assert_eq!(prefs.effective().unwrap().max_ratio,ratio);assert_eq!(GraphicsPrefs::load(&saved).effective().unwrap(),prefs.effective().unwrap());assert_eq!(member(prefs.custom().unwrap(),"future"),r#"{"keep":7}"#);}
 let before=prefs.custom().unwrap().to_owned();let writes=saved.log.len();assert!(prefs.with_sharpness(5).is_err());assert_eq!(prefs.edit_sharpness(5,&mut saved),PersistenceOutcome::Failed);assert_eq!(prefs.custom(),Some(before.as_str()));assert_eq!(saved.log.len(),writes);assert!(!saved.map.contains_key("maxRatio"));
}

#[test]
fn next_start_textures_preserve_source_opaque_members_and_do_not_change_other_consumers(){
 let mut saved=store(&[("graphics","high")]);let mut custom=object(&custom_from(Tier::High)).unwrap();custom.set("future",raw(r#"{"keep":7}"#)).unwrap();saved.map.insert("graphicsCustom".into(),custom.encode());let mut prefs=GraphicsPrefs::load(&saved);
 let active=prefs.textures_at_start();assert!(!active);let before=prefs.effective().unwrap();let preview=prefs.with_textures(true);let mut expected=before;expected.tier=Tier::Ultra;expected.half_textures=true;assert_eq!(preview.effective().unwrap(),expected);assert!(saved.log.is_empty());assert_eq!(prefs.effective().unwrap(),before);
 assert_eq!(prefs.edit_textures(true,&mut saved),PersistenceOutcome::Stored);assert_eq!(member(prefs.custom().unwrap(),"textures"),r#""half""#);assert_eq!(member(prefs.custom().unwrap(),"future"),r#"{"keep":7}"#);assert!(!active,"current process policy was a captured value");assert!(GraphicsPrefs::load(&saved).textures_at_start());
 assert_eq!(prefs.edit_textures(false,&mut saved),PersistenceOutcome::Stored);assert_eq!(member(prefs.custom().unwrap(),"textures"),r#""full""#);assert!(!GraphicsPrefs::load(&saved).textures_at_start());assert!(!saved.map.contains_key("textures"));
 for tier in [Tier::Lowest,Tier::Low,Tier::Medium,Tier::High,Tier::Ultra]{let p=GraphicsPrefs::load(&store(&[("graphics",tier.as_str())]));assert_eq!(p.textures_at_start(),tier==Tier::Lowest);}
 let unsupported=GraphicsPrefs::load(&store(&[("graphics","custom"),("graphicsCustom",r#"{"textures":"future","future":{"keep":7}}"#)]));assert_eq!(unsupported.texture_choice(),None);assert!(!unsupported.textures_at_start());// Source loadCustom fills omitted members from customFrom(ultra), then spreads saved opaque members.
 let mut expected=object(&custom_from(Tier::Ultra)).unwrap();expected.set("textures",raw(r#""future""#)).unwrap();expected.set("future",raw(r#"{"keep":7}"#)).unwrap();let expected=expected.encode();assert_eq!(unsupported.custom(),Some(expected.as_str()));assert_eq!(member(unsupported.custom().unwrap(),"textures"),r#""future""#);assert_eq!(member(unsupported.custom().unwrap(),"future"),r#"{"keep":7}"#);assert!(unsupported.effective().is_err(),"unsupported texture choice remains unsupported");
}

#[test]
fn actual_samples_chips_preserve_opaque_source_members_and_other_consumers(){
 let mut saved=store(&[("graphics","high")]);let mut custom=object(&custom_from(Tier::High)).unwrap();custom.set("future",raw(r#"{"keep":7}"#)).unwrap();saved.map.insert("graphicsCustom".into(),custom.encode());let mut prefs=GraphicsPrefs::load(&saved);
 let original=prefs.effective().unwrap();let next=prefs.with_samples(0).unwrap();let mut expected=original;expected.tier=Tier::Ultra;expected.samples=0;assert_eq!(next.effective().unwrap(),expected);assert!(saved.log.is_empty());assert_eq!(prefs.effective().unwrap(),original);
 for samples in [0,4]{assert_eq!(prefs.edit_samples(samples,&mut saved),PersistenceOutcome::Stored);assert_eq!(prefs.effective().unwrap().samples,samples);assert_eq!(GraphicsPrefs::load(&saved).effective().unwrap(),prefs.effective().unwrap());assert_eq!(member(prefs.custom().unwrap(),"future"),r#"{"keep":7}"#);}
 let before=prefs.custom().unwrap().to_owned();let writes=saved.log.len();for samples in [1,2,8,u32::MAX]{assert!(prefs.with_samples(samples).is_err());assert_eq!(prefs.edit_samples(samples,&mut saved),PersistenceOutcome::Failed);}assert_eq!(prefs.custom(),Some(before.as_str()));assert_eq!(saved.log.len(),writes);assert!(!saved.map.contains_key("samples"));
 let before=prefs.effective().unwrap();for (chip,distance) in VIEW_DISTANCE_CHIPS.into_iter().enumerate(){assert_eq!(prefs.edit_view_distance(chip as u8,&mut saved),PersistenceOutcome::Stored);let mut expected=before;expected.view=f64::from(distance);assert_eq!(prefs.effective().unwrap(),expected);assert_eq!(GraphicsPrefs::load(&saved).effective().unwrap(),expected);assert_eq!(member(prefs.custom().unwrap(),"future"),r#"{"keep":7}"#);}
 let before=prefs.custom().unwrap().to_owned();let writes=saved.log.len();assert!(prefs.with_view_distance(6).is_err());assert_eq!(prefs.edit_view_distance(6,&mut saved),PersistenceOutcome::Failed);assert_eq!(prefs.custom(),Some(before.as_str()));assert_eq!(saved.log.len(),writes);assert!(!saved.map.contains_key("view"));

}

#[test]
fn people_shadow_chips_preserve_opaque_source_members_and_other_consumers(){
 let mut saved=store(&[("graphics","high")]);let mut custom=object(&custom_from(Tier::High)).unwrap();custom.set("future",raw(r#"{"keep":7}"#)).unwrap();saved.map.insert("graphicsCustom".into(),custom.encode());let mut prefs=GraphicsPrefs::load(&saved);
 let before=prefs.effective().unwrap();let next=prefs.with_people_shadows(true);let mut expected=before;expected.tier=Tier::Ultra;expected.people_simple=true;assert_eq!(next.effective().unwrap(),expected);assert!(saved.log.is_empty());assert_eq!(prefs.effective().unwrap(),before);
 for simple in [true,false]{assert_eq!(prefs.edit_people_shadows(simple,&mut saved),PersistenceOutcome::Stored);assert_eq!(prefs.effective().unwrap().people_simple,simple);assert_eq!(GraphicsPrefs::load(&saved).effective().unwrap(),prefs.effective().unwrap());assert_eq!(member(prefs.custom().unwrap(),"future"),r#"{"keep":7}"#);let mut expected=before;expected.tier=Tier::Ultra;expected.people_simple=simple;assert_eq!(prefs.effective().unwrap(),expected);}
 assert!(!saved.map.contains_key("people"));let unsupported=GraphicsPrefs::load(&store(&[("graphics","custom"),("graphicsCustom",r#"{"people":"future","future":{"keep":7}}"#)]));assert!(unsupported.effective().is_err());assert_eq!(member(unsupported.custom().unwrap(),"people"),r#""future""#);
}

#[test]
fn actual_probe_custom_boolean_preserves_opaque_members_and_other_consumers(){
 let mut saved=store(&[("graphics","high")]);let mut custom=object(&custom_from(Tier::High)).unwrap();custom.set("future",raw(r#"{"keep":7}"#)).unwrap();saved.map.insert("graphicsCustom".into(),custom.encode());let mut prefs=GraphicsPrefs::load(&saved);
 let before=prefs.effective().unwrap();let next=prefs.with_probe(true);let mut expected=before;expected.tier=Tier::Ultra;expected.probe=true;assert_eq!(next.effective().unwrap(),expected);assert!(saved.log.is_empty());assert_eq!(prefs.effective().unwrap(),before);
 for on in [true,false]{assert_eq!(prefs.edit_probe(on,&mut saved),PersistenceOutcome::Stored);assert_eq!(prefs.effective().unwrap().probe,on);assert_eq!(GraphicsPrefs::load(&saved).effective().unwrap(),prefs.effective().unwrap());assert_eq!(member(prefs.custom().unwrap(),"future"),r#"{"keep":7}"#);let mut expected=before;expected.tier=Tier::Ultra;expected.probe=on;assert_eq!(prefs.effective().unwrap(),expected);}
 assert!(!saved.map.contains_key("probe"));let unsupported=GraphicsPrefs::load(&store(&[("graphics","custom"),("graphicsCustom",r#"{"probe":"future","future":{"keep":7}}"#)]));// Source graphics.ts uses own.probe ?1:0; opaque nonempty strings are truthy.
 assert!(unsupported.effective().unwrap().probe);assert_eq!(member(unsupported.custom().unwrap(),"probe"),r#""future""#);assert_eq!(member(unsupported.custom().unwrap(),"future"),r#"{"keep":7}"#);
}

#[test]
fn actual_close_facade_tiers_follow_cached_effective_and_preserve_opaque_custom(){
    for (key,walls,reach) in [("lowest",0,0.),("low",8,20.),("medium",12,27.),("high",24,42.),("ultra",36,56.),("max",54,84.)]{
        let saved=store(&[("graphics","custom"),("graphicsCustom",&format!(r#"{{"street":"{key}","future":{{"keep":7}}}}"#))]);
        let prefs=GraphicsPrefs::load(&saved);let actual=prefs.effective().unwrap().street;
        let q=actual.close_facades().unwrap();assert_eq!((q.walls,q.reach,q.keep()),(walls,reach,reach+8.));
        assert!(saved.log.is_empty());assert_eq!(member(prefs.custom().unwrap(),"future"),r#"{"keep":7}"#);
        let mut foreign=actual;foreign.wall_reach+=0.1;assert!(foreign.close_facades().is_none());
        let mut foreign=actual;foreign.walls=55;assert!(foreign.close_facades().is_none());
        let mut foreign=actual;foreign.wall_reach=f64::NAN;assert!(foreign.close_facades().is_none());
    }
    let opaque=GraphicsPrefs::load(&store(&[("graphics","custom"),("graphicsCustom",r#"{"street":"future","future":{"keep":7}}"#)]));
    assert_eq!(member(opaque.custom().unwrap(),"future"),r#"{"keep":7}"#);
}

#[test]
fn large_source_models_keep_exact_street_near_hysteresis_and_reject_invalid_distances(){
    for key in ["lowest","low","medium","high","ultra","max"]{
        let q=Street::from_source(key).unwrap();
        for base in [12.,32.,50.,60.]{
            let enter=base*q.few_reach;let keep=enter*1.15;
            assert!(q.few_near(false,(enter-1.).powi(2),base));
            assert!(!q.few_near(false,enter*enter,base));
            assert!(q.few_near(true,(keep-1.).powi(2),base));
            assert!(!q.few_near(true,keep*keep,base));
        }
        assert!(!q.few_near(true,f64::INFINITY,50.));assert!(!q.few_near(true,f64::NAN,50.));
        assert!(!q.few_near(true,-1.,50.));assert!(!q.few_near(true,1.,f64::INFINITY));
        assert!(!q.few_near(true,1.,-50.));let mut invalid=q;invalid.few_reach=f64::NAN;assert!(!invalid.few_near(false,0.,50.));
    }
}

#[test]
fn actual_population_factors_preserve_opaque_source_members_and_constructor_intent(){
 let mut saved=store(&[("graphics","high")]);let mut custom=object(&custom_from(Tier::High)).unwrap();custom.set("future",raw(r#"{"keep":7}"#)).unwrap();saved.map.insert("graphicsCustom".into(),custom.encode());let mut prefs=GraphicsPrefs::load(&saved);
 let original=prefs.effective().unwrap();assert_eq!(prefs.saved_crowd_at_start().unwrap(),Some(1.));
 for kind in [PopulationKind::Crowd,PopulationKind::Traffic]{for hundredths in POPULATION_CHIPS.into_iter().chain([0,10,170,1000]){
  let edit=PopulationEdit{kind,hundredths};let mut expected=prefs.effective().unwrap();expected.tier=Tier::Ultra;match kind{PopulationKind::Crowd=>expected.crowd=edit.factor(),PopulationKind::Traffic=>expected.traffic=edit.factor()}
  let before=prefs.effective().unwrap();let writes=saved.log.len();assert_eq!(prefs.with_population(edit).unwrap().effective().unwrap(),expected);assert_eq!(prefs.effective().unwrap(),before);assert_eq!(saved.log.len(),writes);
  assert_eq!(prefs.edit_population(edit,&mut saved),PersistenceOutcome::Stored);assert_eq!(prefs.effective().unwrap(),expected);assert_eq!(GraphicsPrefs::load(&saved).effective().unwrap(),expected);assert_eq!(member(prefs.custom().unwrap(),"future"),r#"{"keep":7}"#);
 }}
 assert_eq!(prefs.saved_crowd_at_start().unwrap(),Some(10.));assert_eq!(original.crowd,1.);assert!(!saved.map.contains_key("crowd"));assert!(!saved.map.contains_key("traffic"));
 let before=prefs.custom().unwrap().to_owned();let writes=saved.log.len();for hundredths in [1,26,1001,u16::MAX]{let edit=PopulationEdit{kind:PopulationKind::Crowd,hundredths};assert!(prefs.with_population(edit).is_err());assert_eq!(prefs.edit_population(edit,&mut saved),PersistenceOutcome::Failed);}assert_eq!(prefs.custom(),Some(before.as_str()));assert_eq!(saved.log.len(),writes);
 let opaque=GraphicsPrefs::load(&store(&[("graphics","high"),("graphicsCustom",r#"{"crowd":"future","future":{"keep":7}}"#)]));assert!(opaque.saved_crowd_at_start().is_err());assert_eq!(member(opaque.custom().unwrap(),"crowd"),r#""future""#);
}

#[test]
fn street_model_candidates_preserve_custom_fields_and_commit_only_after_acceptance() {
    let mut storage=store(&[("graphics","high"),("graphicsCustom",r#"{"street":"medium","view":700,"ground":1,"future":23}"#)]);
    let mut prefs=GraphicsPrefs::load(&storage);
    assert!(prefs.with_street_models(6).is_err());
    for (chip,key) in STREETS.iter().enumerate() {
        let prior=prefs.clone();
        let candidate=prefs.with_street_models(chip as u8).unwrap();
        let effective=candidate.effective().unwrap();
        assert_eq!(effective.street,Street::from_source(key).unwrap());
        assert_eq!(effective.street.model_chip(),Some(chip as u8));
        assert_eq!(prefs.choice,prior.choice);
        assert_eq!(prefs.custom(),prior.custom());
        assert_eq!(prefs.accept_custom_candidate(candidate,&mut storage),PersistenceOutcome::Stored);
        let loaded=GraphicsPrefs::load(&storage);
        assert_eq!(loaded.effective().unwrap(),effective);
        let json:serde_json::Value=serde_json::from_str(loaded.custom().unwrap()).unwrap();
        assert_eq!(json["view"],700);
        assert_eq!(json["ground"],1);
        assert_eq!(json["future"],23);
    }
}

#[test]
#[cfg(not(target_arch="wasm32"))]
fn editing_a_preset_restores_the_stored_custom_union_before_changing_one_chip() {
    use crate::settings::Edit;
    let mut storage=store(&[("graphics","low"),("graphicsCustom",r#"{"street":"max","view":700,"post":true,"traffic":1.5,"future":23}"#)]);
    let mut prefs=GraphicsPrefs::load(&storage);
    let custom=prefs.with_manual_choice(Choice::Custom).unwrap().effective().unwrap();
    let candidate=Edit::Glow(false).custom_candidate(&prefs).unwrap();
    assert_eq!(candidate.effective().unwrap(),Effective{post:false,..custom});
    assert_eq!(prefs.choice,Choice::Low);
    assert!(storage.log.is_empty());
    assert!(Edit::Ambient(4).custom_candidate(&prefs).is_err());
    assert!(Edit::Water(false).custom_candidate(&prefs).is_err());
    assert_eq!(prefs.accept_custom_candidate(candidate,&mut storage),PersistenceOutcome::Stored);
    let loaded=GraphicsPrefs::load(&storage);
    assert_eq!(loaded.effective().unwrap(),Effective{post:false,..custom});
    assert!(loaded.custom().unwrap().contains("\"future\":23"));
}

#[test]
fn launch_graphics_are_session_only_and_custom_starts_from_ultra() {
    let saved=store(&[("graphics","lowest"),("water","off")]);
    let mut prefs=GraphicsPrefs::load(&saved);
    prefs.apply_launch(Some(Choice::Custom),Some(true));
    assert_eq!(prefs.custom(),Some(custom_from(Tier::Ultra).as_str()));
    assert!(prefs.water_effective());
    assert_eq!(GraphicsPrefs::load(&saved).choice,Choice::Lowest);
    assert!(!GraphicsPrefs::load(&saved).water());
    assert!(saved.log.is_empty());
    let saved=store(&[("graphics","high"),("graphicsCustom",r#"{"crowd":0.6,"future":7}"#)]);
    let mut prefs=GraphicsPrefs::load(&saved);
    let custom=prefs.custom().unwrap().to_owned();
    prefs.apply_launch(Some(Choice::Custom),None);
    assert_eq!(prefs.effective().unwrap().crowd,0.6);
    assert_eq!(prefs.custom(),Some(custom.as_str()));
}
