//! MIDI output behind a trait so the backend can change (CLAUDE.md).
//!
//! Current backend: midir (WinMM) writing to an existing port, e.g. a loopMIDI
//! or Bome virtual port, or a Windows MIDI Services loopback endpoint exposed
//! to WinMM. Creating a virtual port ourselves needs the Windows MIDI Services
//! SDK; that would be another `MidiOut` implementation.

use midir::{MidiOutput, MidiOutputConnection};

pub trait MidiOut: Send {
    fn send(&mut self, msg: &[u8]) -> anyhow::Result<()>;
    fn name(&self) -> String;
}

pub struct MidirOut {
    conn: MidiOutputConnection,
    name: String,
}

impl MidiOut for MidirOut {
    fn send(&mut self, msg: &[u8]) -> anyhow::Result<()> {
        self.conn.send(msg).map_err(|e| anyhow::anyhow!("MIDI send failed: {e}"))
    }
    fn name(&self) -> String {
        self.name.clone()
    }
}

pub fn list_ports() -> Vec<String> {
    let Ok(out) = MidiOutput::new("mikro-mk3-list") else { return vec![] };
    out.ports().iter().filter_map(|p| out.port_name(p).ok()).collect()
}

/// Open the first output port whose name contains `pattern` (case-insensitive).
pub fn open(pattern: &str) -> anyhow::Result<MidirOut> {
    if pattern.trim().is_empty() {
        anyhow::bail!("no MIDI port configured");
    }
    let out = MidiOutput::new("mikro-mk3")?;
    let want = pattern.to_lowercase();
    let ports = out.ports();
    let port = ports
        .iter()
        .find(|p| out.port_name(p).map(|n| n.to_lowercase().contains(&want)).unwrap_or(false))
        .ok_or_else(|| anyhow::anyhow!("no MIDI output port matching \"{pattern}\""))?
        .clone();
    let name = out.port_name(&port)?;
    let conn = out.connect(&port, "mikro-mk3-out").map_err(|e| anyhow::anyhow!("open \"{name}\": {e}"))?;
    Ok(MidirOut { conn, name })
}
