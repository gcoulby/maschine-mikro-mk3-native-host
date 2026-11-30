//! Feed a captures/hidlogs session log through the real decoder + engine with
//! the user's config, and print what the engine does around SHIFT.
use mikro_core::engine::{Effect, Engine};
use mikro_core::protocol::InputDecoder;
use mikro_core::session::Session;
use std::time::{Duration, Instant};

fn main() -> anyhow::Result<()> {
    let path = std::env::args().nth(1).expect("log path");
    let (cfg, w) = mikro_core::Config::load_or_create()?;
    println!("config warnings: {w:?}; encoder {:?}; window {} ms", cfg.encoder.mode, cfg.pads.velocity_window_ms);
    let mut e = Engine::new(cfg, Session::default());
    let mut dec = InputDecoder::default();
    let t0 = Instant::now();
    for ln in std::fs::read_to_string(path)?.lines() {
        if ln.trim().is_empty() || ln.starts_with('#') {
            continue;
        }
        let mut it = ln.split_whitespace();
        let t: f64 = it.next().unwrap().parse()?;
        let _id = it.next();
        let bytes: Vec<u8> = it.map(|h| u8::from_str_radix(h, 16).unwrap()).collect();
        let now = t0 + Duration::from_secs_f64(t / 1000.0);
        let mut evs = vec![];
        dec.feed(&bytes, &mut evs);
        let mut fx = vec![];
        for ev in evs {
            fx.extend(e.handle(ev, now));
        }
        fx.extend(e.tick(now));
        for f in fx {
            match f {
                Effect::Log(s) => println!("{:8.3} LOG {s}", t / 1000.0),
                Effect::Midi(m) if m[0] != 0xF8 && (m[0] & 0xF0) == 0x90 => println!("{:8.3} NOTE {m:02X?} shift={}", t / 1000.0, e.shift()),
                _ => {}
            }
        }
        if t > 80_000.0 {
            break;
        }
    }
    println!("final transpose {}", e.perform.s.pad_transpose);
    Ok(())
}
