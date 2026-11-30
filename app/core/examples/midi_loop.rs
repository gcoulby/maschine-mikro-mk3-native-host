//! Loopback check: send notes to an output port whose name contains ARG, and see if they come back on any input.
use std::{sync::mpsc, time::Duration};
fn main() -> anyhow::Result<()> {
    let pat = std::env::args().nth(1).unwrap_or_else(|| "Mikro".into()).to_lowercase();
    let mi = midir::MidiInput::new("loopcheck-in")?;
    let mo = midir::MidiOutput::new("loopcheck-out")?;
    println!("inputs:");
    for p in mi.ports() { println!("  {}", mi.port_name(&p)?); }
    println!("outputs:");
    for p in mo.ports() { println!("  {}", mo.port_name(&p)?); }
    let (tx, rx) = mpsc::channel();
    let mut conns = vec![];
    for p in mi.ports() {
        let name = mi.port_name(&p)?;
        let mi = midir::MidiInput::new("loopcheck-in")?;
        let tx = tx.clone();
        let n2 = name.clone();
        match mi.connect(&p, "lc", move |_, m, _| { let _ = tx.send((n2.clone(), m.to_vec())); }, ()) {
            Ok(c) => conns.push(c),
            Err(e) => println!("  cannot open input {name}: {e}"),
        }
    }
    let op = mo.ports().into_iter().find(|p| mo.port_name(p).map(|n| n.to_lowercase().contains(&pat)).unwrap_or(false)).ok_or_else(|| anyhow::anyhow!("no output matching"))?;
    println!("sending to {}", mo.port_name(&op)?);
    let mut c = mo.connect(&op, "lc")?;
    for _ in 0..3 { c.send(&[0x90, 60, 100])?; std::thread::sleep(Duration::from_millis(50)); c.send(&[0x80, 60, 0])?; }
    std::thread::sleep(Duration::from_millis(500));
    let got: Vec<_> = rx.try_iter().collect();
    println!("received {} messages", got.len());
    for (n, m) in got.iter().take(6) { println!("  {n}: {m:02X?}"); }
    Ok(())
}
