//! Stills of the game to PNGs, headless: each state it can be in.
//!
//! cargo run --release -p client --example scenes -- target/scenes [low|high] [NAME]

use std::path::PathBuf;

use client::frame;
use client::sea::Quality;
use client::session::Session;
use game::{Controls, Flick, Phase, RodKind};
use lightrender::{Offscreen, write_png};

const FRAME: f32 = 1.0 / 60.0;

fn run(s: &mut Session, secs: f32, done: impl Fn(&Phase) -> bool) {
    for i in 0..(secs / FRAME) as usize {
        if done(&s.game.phase) {
            return;
        }
        if let Some(f) = s.game.fight() {
            s.held.heading += (f.bearing - s.held.heading) * 0.06;
            let strain = s.game.strain();
            s.held.reel = if strain < 0.6 { 1.1 } else { 0.0 };
            if i % 75 == 0 && strain < 0.45 {
                s.flick(Flick::Back(0.5));
            }
        }
        s.tick(FRAME);
    }
}

fn main() {
    let mut args = std::env::args().skip(1);
    let out = PathBuf::from(args.next().unwrap_or_else(|| "target/scenes".into()));
    let quality = if args.next().is_some_and(|q| q == "low") {
        Quality::Low
    } else {
        Quality::High
    };
    std::fs::create_dir_all(&out).expect("the output directory can be made");
    let size = [1280, 720];
    let mut off = Offscreen::new(art::installed(), size).expect("a GPU adapter");
    let only = args.next();
    let mut shoot = |name: &str, s: &Session| {
        if only.as_ref().is_some_and(|o| !name.contains(o.as_str())) {
            return;
        }
        let (view, scene) = frame::build(s, size);
        off.set_ocean(Some(scene.ocean.clone()));
        let rgba = off.render(&view, &scene.draw());
        let path = out.join(format!("{name}.png"));
        write_png(&path, size, &rgba).expect("the PNG writes");
        println!("{}: {} triangles", path.display(), off.triangles());
    };
    let never = |_: &Phase| false;
    let fresh = |rod, seed| {
        let mut s = Session::new(rod, seed, quality);
        s.playing = true;
        s.seconds = 20.0;
        s
    };

    let mut s = fresh(RodKind::Boat, 4);
    run(&mut s, 1.0, never);
    shoot("1-ready", &s);
    s.flick(Flick::Forward(0.7));
    run(&mut s, 0.5, never);
    shoot("2-cast", &s);
    run(&mut s, 9.0, |p| matches!(p, Phase::Waiting { .. }));
    run(&mut s, 1.2, never);
    shoot("3-waiting", &s);
    run(&mut s, 20.0, |p| matches!(p, Phase::Hooked(_)));
    run(&mut s, 1.6, never);
    shoot("4-hooked", &s);

    // A fish up near the boat, then landed.
    for (name, rod, seed) in [("a", RodKind::Light, 2), ("b", RodKind::BigGame, 3)] {
        let mut s = fresh(rod, seed);
        s.flick(Flick::Forward(0.2));
        run(&mut s, 20.0, |p| matches!(p, Phase::Hooked(_)));
        run(
            &mut s,
            120.0,
            |p| !matches!(p, Phase::Hooked(f) if f.depth > 0.9),
        );
        shoot(&format!("5-near-{name}"), &s);
        run(&mut s, 120.0, |p| !matches!(p, Phase::Hooked(_)));
        println!("{:?}", s.game.phase);
        run(&mut s, 0.5, never);
        shoot(&format!("6-leap-{name}"), &s);
        run(&mut s, 2.5, never);
        shoot(&format!("7-landed-{name}"), &s);
    }

    let mut s = fresh(RodKind::Light, 9);
    s.flick(Flick::Forward(0.4));
    run(&mut s, 20.0, |p| matches!(p, Phase::Hooked(_)));
    while matches!(s.game.phase, Phase::Hooked(_)) {
        s.held = Controls {
            heading: -0.8,
            reel: 2.0,
        };
        s.flick(Flick::Back(1.0));
        s.tick(FRAME);
    }
    run(&mut s, 0.6, never);
    shoot("8-broke", &s);
}
