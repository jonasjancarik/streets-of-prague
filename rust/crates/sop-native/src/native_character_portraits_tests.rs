use super::*;
use sop_app::character::Key;
use sop_render::portraits::{Kind, Level};

fn image(kind: Kind) -> Rgba {
    Rgba {
        kind,
        levels: vec![Level {
            width: 1,
            height: 1,
            pixels: vec![0; 4],
        }],
    }
}
fn picker(current: Character) -> Picker {
    let mut p = Picker::default();
    p.open(current);
    p
}
/// Credit token that counts its own drops.
struct Credit(std::rc::Rc<std::cell::Cell<u32>>);
impl Drop for Credit {
    fn drop(&mut self) {
        self.0.set(self.0.get() + 1);
    }
}
fn heads_done(generation: u64, credit: Credit) -> Decoded<Credit> {
    Decoded {
        generation,
        job: Job::Heads,
        images: (0..pictures::SLOTS)
            .map(|n| (n, Ok(image(Kind::Head))))
            .collect(),
        credit,
    }
}

#[test]
fn nothing_loads_before_the_renderer_is_prepared_or_without_the_picker() {
    let mut p = Portraits::<()>::default();
    let open = picker(None);
    assert_eq!(p.request(Some(&open)), None, "not prepared");
    p.set_prepared(Ok(()));
    assert_eq!(p.request(None), None, "picker closed");
    let r = p.request(Some(&open)).unwrap();
    assert_eq!(r.job, Job::Heads);
    assert_eq!(
        p.request(Some(&open)),
        None,
        "someone new shows ?, heads in flight"
    );
    let mut refused = Portraits::<()>::default();
    refused.set_prepared(Err("no".into()));
    assert!(!refused.wants_preparation());
    assert_eq!(refused.request(Some(&open)), None);
    assert_eq!(refused.status(Some(&open))["unavailable"], "no");
}

#[test]
fn heads_upload_bounded_per_frame_and_credit_returns_after_the_last() {
    let drops = std::rc::Rc::new(std::cell::Cell::new(0));
    let mut p = Portraits::default();
    p.set_prepared(Ok(()));
    let open = picker(None);
    let r = p.request(Some(&open)).unwrap();
    p.decoded(heads_done(r.generation, Credit(drops.clone())));
    assert_eq!(p.pending_bytes(), 14 * 4);
    let mut uploaded = Vec::new();
    p.upload(None, |n, _| {
        uploaded.push(n);
        Ok(())
    });
    assert_eq!(uploaded.len(), HEADS_PER_FRAME);
    assert_eq!(drops.get(), 0, "credit held while heads remain on the CPU");
    p.upload(None, |n, _| {
        uploaded.push(n);
        Ok(())
    });
    assert_eq!(uploaded, (0..14).collect::<Vec<_>>());
    assert_eq!(drops.get(), 1);
    assert!(p.ready(&open));
    assert_eq!(p.status(Some(&open))["heads_resident"], 14);
}

#[test]
fn large_follows_the_view_and_a_stale_one_is_dropped_unseen() {
    let drops = std::rc::Rc::new(std::cell::Cell::new(0));
    let mut p = Portraits::default();
    p.set_prepared(Ok(()));
    let mut open = picker(Some(8));
    let heads = p.request(Some(&open)).unwrap();
    let large = p.request(Some(&open)).unwrap();
    assert_eq!(large.job, Job::Large(8), "the pick is in view on opening");
    assert_eq!(p.request(Some(&open)), None, "one large decode at a time");
    // Focus moves on while 8 decodes: Source previews the focused tile.
    open.input(Key::Down);
    assert_eq!(open.shown(), Some(9));
    p.decoded(Decoded {
        generation: large.generation,
        job: Job::Large(8),
        images: vec![(8, Ok(image(Kind::Large)))],
        credit: Credit(drops.clone()),
    });
    let mut shown = Vec::new();
    p.upload(open.shown(), |n, i| {
        if i.kind == Kind::Large {
            shown.push(n)
        }
        Ok(())
    });
    assert!(shown.is_empty(), "stale large never reaches the screen");
    assert_eq!(drops.get(), 1, "its credit returned");
    let next = p.request(Some(&open)).unwrap();
    assert_eq!(next.job, Job::Large(9));
    p.decoded(Decoded {
        generation: next.generation,
        job: Job::Large(9),
        images: vec![(9, Ok(image(Kind::Large)))],
        credit: Credit(drops.clone()),
    });
    p.upload(open.shown(), |n, i| {
        if i.kind == Kind::Large {
            shown.push(n)
        }
        Ok(())
    });
    assert_eq!(shown, vec![9]);
    assert_eq!(p.status(Some(&open))["large"], "male-adult-07");
    assert_eq!(p.request(Some(&open)), None, "resident: nothing to do");
    let _ = heads;
}

#[test]
fn release_cancels_by_generation_and_drops_held_credit() {
    let drops = std::rc::Rc::new(std::cell::Cell::new(0));
    let mut p = Portraits::default();
    p.set_prepared(Ok(()));
    let open = picker(None);
    let r = p.request(Some(&open)).unwrap();
    p.decoded(heads_done(r.generation, Credit(drops.clone())));
    p.release();
    assert_eq!(
        drops.get(),
        1,
        "pending pictures and credit dropped on release"
    );
    assert!(!p.prepared() && p.wants_preparation());
    // The old job's late result is dropped, credit with it.
    p.decoded(heads_done(r.generation, Credit(drops.clone())));
    assert_eq!(drops.get(), 2);
    assert_eq!(p.pending_bytes(), 0);
    p.set_prepared(Ok(()));
    let again = p.request(Some(&open)).unwrap();
    assert_eq!(
        again.job,
        Job::Heads,
        "the next screen reloads from the files"
    );
    assert_ne!(again.generation, r.generation);
}

#[test]
fn invoice_constants_are_exact() {
    assert_eq!(pictures::GPU_BYTES, 6_362_496);
    assert_eq!(HEADS_CREDIT, 3_801_088);
    assert_eq!(LARGE_CREDIT, 2_962_144);
    assert_eq!(MAX_FRAME_UPLOAD_BYTES, 4_003_200);
}

#[test]
fn worker_credit_is_counted_old_beside_new_until_late_results_drop() {
    let mut p = Portraits::<()>::default();
    p.set_prepared(Ok(()));
    let open = picker(Some(3));
    let heads = p.request(Some(&open)).unwrap();
    p.started(heads);
    let large = p.request(Some(&open)).unwrap();
    p.started(large);
    let s = p.status(Some(&open));
    assert_eq!(s["invoice"]["workers"], 2);
    assert_eq!(
        s["invoice"]["worker_credit_bytes"],
        HEADS_CREDIT + LARGE_CREDIT
    );
    assert_eq!(s["invoice"]["gpu_bytes"], 6_362_496);
    // The screen closes with both jobs running: GPU gone, credit still out.
    p.release();
    let s = p.status(None);
    assert_eq!(s["invoice"]["gpu_bytes"], 0);
    assert_eq!(
        s["invoice"]["worker_credit_bytes"],
        HEADS_CREDIT + LARGE_CREDIT
    );
    // A new screen's heads run beside the old ones (each funded separately).
    p.set_prepared(Ok(()));
    let again = p.request(Some(&open)).unwrap();
    p.started(again);
    assert_eq!(p.status(None)["invoice"]["workers"], 3);
    p.decoded(heads_done_unit(heads.generation));
    p.decoded(Decoded {
        generation: large.generation,
        job: large.job,
        images: vec![(3, Ok(image(Kind::Large)))],
        credit: (),
    });
    let s = p.status(Some(&open));
    assert_eq!(s["invoice"]["workers"], 1);
    assert_eq!(s["invoice"]["worker_credit_bytes"], HEADS_CREDIT);
    assert_eq!(
        p.pending_bytes(),
        0,
        "old results never reach the new screen"
    );
    p.decoded(heads_done_unit(again.generation));
    assert_eq!(
        p.status(Some(&open))["invoice"]["held_credit_bytes"],
        HEADS_CREDIT
    );
    for _ in 0..2 {
        p.upload(Some(3), |_, _| Ok(()));
    }
    let s = p.status(Some(&open));
    assert_eq!(s["invoice"]["held_credit_bytes"], 0);
    assert_eq!(s["invoice"]["worker_credit_bytes"], 0);
    assert_eq!(s["heads_resident"], 14);
}

#[test]
fn failures_are_said_and_not_retried_in_a_loop() {
    let mut p = Portraits::<()>::default();
    p.set_prepared(Ok(()));
    let open = picker(Some(2));
    let h = p.request(Some(&open)).unwrap();
    let mut images: Vec<_> = (0..pictures::SLOTS)
        .map(|n| (n, Ok(image(Kind::Head))))
        .collect();
    images[5].1 = Err("decode".into());
    p.decoded(Decoded {
        generation: h.generation,
        job: Job::Heads,
        images,
        credit: (),
    });
    let l = p.request(Some(&open)).unwrap();
    p.decoded(Decoded {
        generation: l.generation,
        job: Job::Large(2),
        images: vec![(2, Err("missing".into()))],
        credit: (),
    });
    assert_eq!(p.request(Some(&open)), None, "failed large is not retried");
    p.upload(Some(2), |_, i| {
        assert_eq!(i.kind, Kind::Head);
        Ok(())
    });
    assert!(!p.ready(&open), "13 heads take two bounded frames");
    p.upload(Some(2), |_, i| {
        assert_eq!(i.kind, Kind::Head);
        Ok(())
    });
    assert!(p.ready(&open), "failures settle readiness");
    let s = p.status(Some(&open));
    assert_eq!(s["heads_failed"][0], "female-adult-14");
    assert_eq!(s["large_failed"], "female-adult-05", "AVATARS[2]");
    // Credit refusals retry, then stop.
    let mut q = Portraits::<()>::default();
    q.set_prepared(Ok(()));
    for _ in 0..MAX_DEFERRALS {
        let r = q.request(Some(&open)).expect("retried next frame");
        q.defer(r);
    }
    assert_eq!(
        q.status(Some(&open))["error"],
        "portrait CPU credit unavailable"
    );
    assert_eq!(q.status(Some(&open))["heads"], "done");
}

fn resident(p: &mut Portraits<()>, open: &Picker) {
    let h = p.request(Some(open)).unwrap();
    p.decoded(heads_done_unit(h.generation));
    if let Some(l) = p.request(Some(open)) {
        let Job::Large(c) = l.job else { panic!() };
        p.decoded(Decoded {
            generation: l.generation,
            job: l.job,
            images: vec![(c, Ok(image(Kind::Large)))],
            credit: (),
        });
    }
    for _ in 0..3 {
        p.upload(open.shown(), |_, _| Ok(()));
    }
}
fn heads_done_unit(generation: u64) -> Decoded<()> {
    Decoded {
        generation,
        job: Job::Heads,
        images: (0..pictures::SLOTS)
            .map(|n| (n, Ok(image(Kind::Head))))
            .collect(),
        credit: (),
    }
}

#[test]
fn layout_is_bounded_and_draws_only_resident_pictures() {
    let open = picker(Some(8));
    let mut out = Vec::new();
    let mut p = Portraits::<()>::default();
    p.layout(&open, (36, 22), 1920, 1080, &mut out);
    assert!(out.is_empty(), "nothing before the renderer is prepared");
    p.set_prepared(Ok(()));
    p.layout(&open, (36, 22), 1920, 1080, &mut out);
    assert!(
        out.iter().all(|q| q.fill == Fill::Solid),
        "no picture before upload"
    );
    resident(&mut p, &open);
    for (w, h) in [
        (1920, 1080),
        (1280, 720),
        (2560, 1440),
        (3840, 2160),
        (1080, 1920),
    ] {
        p.layout(&open, (36, 22), w, h, &mut out);
        assert!(out.len() <= pictures::MAX_QUADS, "{w}x{h}: {}", out.len());
        let mut packed = Vec::new();
        pictures::pack(&out, w, h, &mut packed).unwrap();
        let heads = out
            .iter()
            .filter(|q| matches!(q.fill, Fill::Head(_)))
            .count();
        let tile = p.status(Some(&open))["tile"].as_f64().unwrap();
        if tile > 0. {
            assert_eq!(heads, 14, "{w}x{h}");
            assert!((32. ..=160.).contains(&tile));
            // Tiles never cover the text panel.
            let text_right = 10. + (36. * 6. + 4.) * 2.;
            let text_bottom = 10. + (22. * 10. + 3.) * 2.;
            for q in out.iter().filter(|q| matches!(q.fill, Fill::Head(_))) {
                assert!(
                    q.rect[0] >= text_right || q.rect[1] >= text_bottom,
                    "{w}x{h}"
                );
            }
        }
        assert_eq!(
            out.iter().filter(|q| q.fill == Fill::Large).count(),
            1,
            "{w}x{h}"
        );
        // Only the focused/picked head is undimmed (here: the same tile).
        assert_eq!(
            out.iter()
                .filter(|q| matches!(q.fill, Fill::Head(_)) && !q.dim)
                .count(),
            heads.min(1)
        );
    }
    p.layout(&open, (36, 22), 1920, 1080, &mut out);
    assert!(
        p.status(Some(&open))["tile"].as_f64().unwrap() >= 96.,
        "1080p heads read"
    );
    p.layout(&open, (36, 22), 1280, 720, &mut out);
    assert!(
        p.status(Some(&open))["tile"].as_f64().unwrap() >= 40.,
        "720p heads read"
    );
    // A window too small for readable heads keeps the text list and the poster.
    p.layout(&open, (36, 22), 800, 500, &mut out);
    assert_eq!(p.status(Some(&open))["tile"], 0.);
    assert!(!out.iter().any(|q| matches!(q.fill, Fill::Head(_))));
    // Someone new each game: "?" in the hero, never a stale large picture.
    let random = picker(None);
    p.layout(&random, (36, 22), 1920, 1080, &mut out);
    assert!(!out.iter().any(|q| q.fill == Fill::Large));
    // Focus on another, not yet loaded: no picture until it is resident.
    let mut moved = picker(Some(8));
    moved.input(Key::Down);
    p.layout(&moved, (36, 22), 1920, 1080, &mut out);
    assert!(!out.iter().any(|q| q.fill == Fill::Large));
}

#[test]
fn captured_960_picker_compact_source_rows_draw_all_heads_and_keep_pointer_identity(){
    use sop_app::persistence::preferences::Lang;
    let mut p=Portraits::<()>::default();p.set_prepared(Ok(()));let open=picker(Some(8));resident(&mut p,&open);
    for lang in [Lang::En,Lang::Cs]{
        let mut rows: [String;6]=std::array::from_fn(|_|String::with_capacity(36*4));open.write_poster_rows(lang,&mut rows,36);
        assert!(!rows[0].is_empty()&&!rows[1].is_empty()&&!rows[3].is_empty()&&!rows[5].is_empty());
        let columns=rows.iter().map(|r|r.chars().count()).max().unwrap();let mut quads=Vec::new();p.layout(&open,(columns,rows.len()),960,640,&mut quads);
        assert!(p.status(Some(&open))["tile"].as_f64().unwrap()>=40.);
        assert_eq!(quads.iter().filter(|q|matches!(q.fill,Fill::Head(_))).count(),14);assert_eq!(quads.iter().filter(|q|q.fill==Fill::Large).count(),1);assert!(quads.len()<=pictures::MAX_QUADS);
        let mut packed=Vec::new();pictures::pack(&quads,960,640,&mut packed).unwrap();
        let text_bottom=10.+(rows.len()as f32*10.+3.)*2.;
        for q in quads.iter().filter(|q|matches!(q.fill,Fill::Head(_))){assert!(q.rect[1]>=text_bottom&&q.rect[0]>=0.&&q.rect[2]<=960.&&q.rect[3]<=640.);}
        p.pointer_presented(false);assert_eq!(p.pointer_tile(20.,20.),None);p.pointer_presented(true);
        for (i,rect) in p.pointer_rects().into_iter().enumerate(){let [x0,y0,x1,y1]=rect.unwrap();assert_eq!(p.pointer_tile(f64::from((x0+x1)/2.),f64::from((y0+y1)/2.)),Some(i));}
    }
}
