//! Dumps demo app state as JSON for the UI screenshot harness (app/screenshots.html).
//! Every screen is rendered by the real Perform engine from a demo session, so the
//! device-screen mirror and transport in the screenshots are what the app would show.
//!
//! cargo run -p mikro-core --example ui_snapshot > app/src/screenshots/demo.json

use std::time::{Duration, Instant};

use mikro_core::config::{bindable_names, Config, MASCHINE_FUNCTIONS};
use mikro_core::music::*;
use mikro_core::perform::{Perform, PerformCmd};
use mikro_core::protocol::BUTTON_NAMES;
use mikro_core::session::{Event, PadMode, Session};
use serde_json::{json, Value};

const STEP: u32 = PPQN / 4;

fn demo_session() -> Session {
    let mut s = Session::default();
    s.bpm = 96.0;
    s.swing = 12;
    s.metronome = true;
    s.scale = 1;
    s.root = 57;
    let ev = |step: u32, sound: u8, vel: u8| Event { tick: step * STEP, len: STEP, sound, note: None, vel, keys: false };
    // Group A: drums. Pattern 1 = groove, 2 = fill, 3 = sparse.
    let a = &mut s.groups[0];
    let p = &mut a.patterns[0];
    for st in [0, 6, 8, 11] {
        p.events.push(ev(st, 0, 112));
    }
    for st in [4, 12] {
        p.events.push(ev(st, 1, 104));
    }
    for st in (0..16).step_by(2) {
        p.events.push(ev(st, 2, if st % 4 == 0 { 96 } else { 70 }));
    }
    p.events.push(ev(14, 3, 88));
    p.events.push(ev(15, 6, 64));
    for st in 0..16 {
        a.patterns[1].events.push(ev(st, 1, 60 + (st as u8) * 4));
    }
    for st in [0, 8] {
        a.patterns[2].events.push(ev(st, 0, 100));
    }
    a.patterns[2].events.push(ev(12, 4, 90));
    // Group B: bass line in Keyboard mode.
    let b = &mut s.groups[1];
    for (st, n) in [(0, 45), (3, 45), (6, 48), (8, 43), (11, 43), (14, 50)] {
        b.patterns[0].events.push(Event { tick: st * STEP, len: STEP * 2, sound: 0, note: Some(n), vel: 100, keys: true });
    }
    // Group C: chords.
    for st in [0, 8] {
        for n in [57, 60, 64] {
            s.groups[2].patterns[0].events.push(Event { tick: st * STEP, len: STEP * 6, sound: 0, note: Some(n), vel: 90, keys: true });
        }
    }
    s.groups[3].patterns[0].events.push(ev(0, 0, 100));
    s.scenes[0] = Some(vec![0, 0, 0, 0, 0, 0, 0, 0]);
    s.scenes[1] = Some(vec![1, 0, 0, 0, 0, 0, 0, 0]);
    s.scenes[2] = Some(vec![2, 0, 0, 0, 0, 0, 0, 0]);
    s.scene = Some(0);
    s.groups[0].selected_sound = 0;
    s
}

struct Demo {
    p: Perform,
    cfg: Config,
    t0: Instant,
    now: Instant,
}

impl Demo {
    fn new(cfg: &Config) -> Self {
        let t0 = Instant::now();
        let mut p = Perform::new(demo_session());
        p.tick(cfg, t0);
        Demo { p, cfg: cfg.clone(), t0, now: t0 }
    }
    fn run(&mut self, ms: u64) {
        for _ in 0..ms / 5 {
            self.now += Duration::from_millis(5);
            self.p.tick(&self.cfg, self.now);
        }
    }
    fn cmd(&mut self, c: PerformCmd) {
        self.p.command(&self.cfg, c);
        self.run(10);
    }
    fn btn(&mut self, name: &str, down: bool) {
        let mut fx = vec![];
        self.p.button(&self.cfg, name, down, self.now, &mut fx);
        self.run(10);
    }
    fn press(&mut self, name: &str) {
        self.btn(name, true);
        self.btn(name, false);
    }
    fn tap(&mut self, pad: usize) {
        let mut fx = vec![];
        self.p.pad_down(&self.cfg, pad, 100, &mut fx);
        self.p.pad_up(pad, &mut fx);
        self.run(10);
    }
    fn enc(&mut self, d: i8) {
        let mut fx = vec![];
        self.p.encoder(&self.cfg, d, &mut fx);
        self.run(10);
    }
    fn play(&mut self, ms: u64) {
        let _ = self.t0;
        self.press("play");
        self.run(ms);
    }
    fn state(&self, page: &str, extra: Value) -> Value {
        let mut snap = json!({
            "buttons": 0, "pads": (vec![0u16; 16]), "pads_on": (vec![false; 16]), "strip": 0, "encoder": 0,
            "shift": false, "last_hit": null, "transport": self.p.view(),
        });
        if let (Some(o), Some(e)) = (snap.as_object_mut(), extra.as_object()) {
            for (k, v) in e {
                o.insert(k.clone(), v.clone());
            }
        }
        json!({ "page": page, "session": self.p.s, "snapshot": snap })
    }
}

fn main() {
    let mut cfg = Config::default();
    cfg.midi.port = "loopMIDI Port".into();
    let mut scenes = serde_json::Map::new();
    let mut add = |name: &str, v: Value| {
        scenes.insert(name.into(), v);
    };

    // Overview / settings pages: idle, Pad mode.
    let d = Demo::new(&cfg);
    for page in ["overview", "pads", "midi", "lights", "help", "about"] {
        add(page, d.state(page, json!({})));
    }

    // Mapping: a pad being hit.
    let mut d = Demo::new(&cfg);
    d.play(700);
    let mut pads = [0u16; 16];
    let mut on = [false; 16];
    pads[12] = 3100;
    on[12] = true;
    pads[13] = 900;
    add("mapping", d.state("mapping", json!({ "pads": pads, "pads_on": on, "last_hit": { "pad": 1, "peak": 3100, "velocity": 104 } })));

    // Perform: Pad mode, playing.
    let mut d = Demo::new(&cfg);
    d.play(1450);
    add("perform", d.state("perform", json!({})));
    add("perform-full", d.state("perform", json!({})));

    // Perform: SHIFT held (pad functions legend on the screen).
    let mut d = Demo::new(&cfg);
    d.p.set_shift(true);
    d.run(10);
    add("perform-shift", d.state("perform", json!({ "shift": true })));

    // Perform: Step mode, a step selected and its note being edited.
    let mut d = Demo::new(&cfg);
    d.cmd(PerformCmd::SetMode(PadMode::Step));
    d.tap(9);
    d.enc(3);
    d.run(3000); // let the value flash clear so the screen shows the step label
    add("perform-step", d.state("perform", json!({})));

    // Perform: Keyboard mode on group B.
    let mut d = Demo::new(&cfg);
    d.cmd(PerformCmd::SelectGroup(1));
    d.cmd(PerformCmd::SetMode(PadMode::Keyboard));
    d.play(900);
    add("perform-keyboard", d.state("perform", json!({})));

    // Perform: Chords mode on group C.
    let mut d = Demo::new(&cfg);
    d.cmd(PerformCmd::SelectGroup(2));
    d.cmd(PerformCmd::SetMode(PadMode::Chords));
    d.enc(2);
    add("perform-chords", d.state("perform", json!({})));

    let out = json!({
        "config": cfg,
        "default_config": Config::default(),
        "controls": { "buttons": BUTTON_NAMES.to_vec(), "bindable": bindable_names(), "maschine": MASCHINE_FUNCTIONS.to_vec() },
        "music": {
            "scales": SCALES.iter().map(|s| s.name).collect::<Vec<_>>(),
            "chords_chromatic": CHORDS_CHROMATIC.iter().map(|c| c.name).collect::<Vec<_>>(),
            "chords_scale": CHORDS_SCALE.iter().map(|c| c.name).collect::<Vec<_>>(),
            "chord_sets": CHORD_SETS.iter().map(|c| c.name).collect::<Vec<_>>(),
            "rates": RATES.iter().map(|r| r.name).collect::<Vec<_>>(),
            "grids": GRIDS.iter().map(|r| r.name).collect::<Vec<_>>(),
        },
        "about": { "version": env!("CARGO_PKG_VERSION"), "tauri": "2.11", "config_path": "C:\\Users\\you\\AppData\\Roaming\\mikro-mk3\\config.toml" },
        "status": {
            "device": { "state": "connected", "serial": "" },
            "midi_port": "loopMIDI Port", "midi_error": null, "ni_apps": [],
            "config_path": "C:\\Users\\you\\AppData\\Roaming\\mikro-mk3\\config.toml",
            "config_warnings": [], "keys_paused": true,
        },
        "ports": ["loopMIDI Port", "Microsoft GS Wavetable Synth"],
        "scenes": scenes,
    });
    println!("{}", serde_json::to_string(&out).unwrap());
}
