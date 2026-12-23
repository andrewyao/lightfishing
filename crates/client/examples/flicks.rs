//! Plays back a recording made with "Record moves" on the phone, and says
//! what the game makes of each movement next to what was asked for.
//!
//! cargo run -p client --example flicks -- lightfishing-moves.csv

use client::phone::{Phone, Reading, Wants};
use game::Flick;

fn main() {
    let path = std::env::args().nth(1).expect("a recording to play");
    let text = std::fs::read_to_string(&path).expect("the recording reads");
    let mut asked: Vec<(f64, &str)> = Vec::new();
    let mut phone = Phone::default();
    let mut now = None;
    let mut heard = String::new();
    let (mut reeled, mut most, mut readings, mut widest) = (0.0, 0.0f32, 0u32, 0.0f32);
    for line in text.lines() {
        let mut parts = line.split(',');
        match parts.next() {
            Some("asked") => {
                let at = parts.next().and_then(|t| t.parse().ok()).expect("a time");
                asked.push((at, parts.next().unwrap_or("")));
            }
            Some("read") => {
                let n: Vec<f64> = parts.map(|p| p.parse().expect("a number")).collect();
                let f = |i: usize| n[i] as f32;
                let is = asked.iter().rposition(|a| a.0 <= n[0]);
                if is != now {
                    if let Some(i) = now {
                        report(asked[i].1, &heard, reeled, most, widest);
                    }
                    if now == Some(0) {
                        phone.aim();
                        phone.wants = Wants::Either;
                    }
                    now = is;
                    heard.clear();
                    (reeled, most, readings, widest) = (0.0, 0.0, 0, 0.0);
                }
                let flick = phone.read(Reading {
                    at: n[1],
                    turned: [f(2), f(3), f(4)],
                    pushed: [f(5), f(6), f(7)],
                });
                match flick {
                    Some(Flick::Forward(p)) => heard.push_str(&format!(" forward {p:.2}")),
                    Some(Flick::Back(p)) => heard.push_str(&format!(" back {p:.2}")),
                    None => {}
                }
                readings += 1;
                reeled += (phone.reel() - reeled) / readings as f32;
                most = most.max(phone.reel());
                widest = widest.max(phone.heading().abs());
            }
            _ => {}
        }
    }
    if let Some(i) = now {
        report(asked[i].1, &heard, reeled, most, widest);
    }
}

fn report(asked: &str, heard: &str, reeled: f32, most: f32, widest: f32) {
    println!(
        "{asked:14} flicks:{:40} reel: {reeled:.1} (most {most:.1}) turns/s, widest {widest:.2}",
        if heard.is_empty() { " none" } else { heard }
    );
}
