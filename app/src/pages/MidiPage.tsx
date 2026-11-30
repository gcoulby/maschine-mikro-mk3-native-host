import { useEffect, useState } from "react";
import { ChevronDown, Music, RefreshCw } from "lucide-react";
import { Button } from "@/components/ui/button";
import { Input } from "@/components/ui/input";
import { Select, SelectContent, SelectItem, SelectTrigger, SelectValue } from "@/components/ui/select";
import { Switch } from "@/components/ui/switch";
import type { Routing } from "@/lib/types";
import { Field, NumberInput, PageHeader, Section } from "@/components/fields";
import type { Mikro } from "@/hooks/useMikro";
import { api } from "@/lib/api";
import { cn } from "@/lib/utils";

export function MidiPage({ m }: { m: Mikro }) {
  const c = m.config!;
  const s = m.status;
  const [ports, setPorts] = useState<string[]>([]);
  const [advanced, setAdvanced] = useState(false);
  const refresh = () => api.midiPorts().then(setPorts);
  useEffect(() => {
    refresh();
  }, []);
  const exact = ports.find((p) => p === c.midi.port);
  const lastTest = m.log.find((e) => e.text.startsWith("test note"));

  return (
    <>
      <PageHeader title="MIDI" description="Where pads, the strip, the encoder and any MIDI bindings are sent." />
      <div className="grid gap-4 xl:grid-cols-2">
        <Section title="Output">
          <div className="grid gap-4">
            <Field label="Port">
              <div className="flex gap-2">
                <Select value={exact ?? ""} onValueChange={(v) => m.update((d) => void (d.midi.port = v))}>
                  <SelectTrigger className="h-8 flex-1">
                    <SelectValue placeholder={c.midi.port ? `Any port containing "${c.midi.port}"` : "Choose a port"} />
                  </SelectTrigger>
                  <SelectContent>
                    {ports.length === 0 && <div className="px-2 py-1.5 text-xs text-muted-foreground">No MIDI outputs found</div>}
                    {ports.map((p) => (
                      <SelectItem key={p} value={p}>{p}</SelectItem>
                    ))}
                  </SelectContent>
                </Select>
                <Button variant="outline" size="icon" className="size-8" onClick={refresh} aria-label="Refresh ports" title="Refresh ports">
                  <RefreshCw className="size-3.5" />
                </Button>
              </div>
            </Field>
            <div className="grid grid-cols-[7rem_1fr] gap-3">
              <Field label="Control channel" hint="CC bindings, Control mode.">
                <NumberInput value={c.midi.channel} min={1} max={16} onChange={(v) => m.update((d) => void (d.midi.channel = v))} />
              </Field>
              <Field
                label="Note routing"
                hint={
                  c.midi.routing === "split"
                    ? "Each group: pads on its channel (A = 1 … H = 8), keyboard/chords on its keys channel (A = 9 … H = 16)."
                    : c.midi.routing === "per_sound"
                      ? "Pad N plays on channel N. Keyboard/chords play the selected pad's channel, like Maschine pitching a sample."
                      : "Everything a group plays goes to the group's channel."
                }
              >
                <Select value={c.midi.routing} onValueChange={(v: Routing) => m.update((d) => void (d.midi.routing = v))}>
                  <SelectTrigger className="h-8"><SelectValue /></SelectTrigger>
                  <SelectContent>
                    <SelectItem value="split">Drums and keys on separate channels</SelectItem>
                    <SelectItem value="per_sound">One channel per sound (pad)</SelectItem>
                    <SelectItem value="per_group">One channel per group</SelectItem>
                  </SelectContent>
                </Select>
              </Field>
            </div>

            <div className="flex items-center gap-3 rounded-md border p-3">
              <span className={cn("size-2 shrink-0 rounded-full", s?.midi_port ? "bg-emerald-500" : "bg-muted-foreground/50")} />
              <div className="min-w-0 flex-1 text-xs">
                <div className="font-medium">{s?.midi_port ? `Connected to ${s.midi_port}` : "Not connected"}</div>
                <div className="truncate text-muted-foreground">
                  {s?.midi_port ? (lastTest ? lastTest.text : "Send a test note and check your DAW receives it.") : (s?.midi_error ?? "Choose a port above.")}
                </div>
              </div>
              <Button size="sm" variant="outline" disabled={!s?.midi_port} onClick={() => api.testMidi()}>
                <Music className="size-3.5" /> Test note
              </Button>
            </div>

            <button
              type="button"
              onClick={() => setAdvanced((a) => !a)}
              className="flex items-center gap-1 justify-self-start text-xs text-muted-foreground hover:text-foreground"
            >
              <ChevronDown className={cn("size-3.5 transition-transform", advanced && "rotate-180")} /> Match by name
            </button>
            {advanced && (
              <Field
                label="Port name contains"
                hint="Connects to the first port whose name contains this text (any case). Useful if the port's name gets a number added after a reconnect."
              >
                <Input className="h-8" value={c.midi.port} onChange={(e) => m.update((d) => void (d.midi.port = e.target.value))} />
              </Field>
            )}
          </div>
        </Section>

        <Section title="Sync and metronome">
          <div className="grid gap-3">
            {(
              [
                ["send_clock", "Send MIDI clock", "24 ppqn at the sequencer tempo, so VCV Rack or a DAW can follow it."],
                ["send_start_stop", "Send Start / Stop", "With PLAY and STOP."],
                ["record_quantize", "Quantize recording", "Snap recorded notes to the step grid."],
              ] as const
            ).map(([k, label, hint]) => (
              <div key={k} className="flex items-center justify-between rounded-md border p-3">
                <div>
                  <div className="text-sm font-medium">{label}</div>
                  <div className="text-xs text-muted-foreground">{hint}</div>
                </div>
                <Switch checked={c.transport[k]} onCheckedChange={(v) => m.update((d) => void (d.transport[k] = v))} />
              </div>
            ))}
            <div className="grid grid-cols-2 gap-3">
              <Field label="Metronome channel" hint="SHIFT + TAP toggles it.">
                <NumberInput value={c.transport.metronome_channel} min={1} max={16} onChange={(v) => m.update((d) => void (d.transport.metronome_channel = v))} />
              </Field>
              <Field label="Metronome note" hint="Accent on beat 1 is an octave up.">
                <NumberInput value={c.transport.metronome_note} min={0} max={115} onChange={(v) => m.update((d) => void (d.transport.metronome_note = v))} />
              </Field>
            </div>
          </div>
        </Section>

        <Section title="Control mode CCs" description="What the encoder sends in Control mode (PLUG-IN) and Macro mode (SHIFT + PLUG-IN).">
          {(["ccs", "macro_ccs"] as const).map((k) => (
            <Field key={k} label={k === "ccs" ? "Parameters 1–8" : "Macros 1–8"} className="mb-3">
              <div className="grid grid-cols-8 gap-1.5">
                {c.control[k].map((v, i) => (
                  <NumberInput key={i} value={v} min={0} max={127} onChange={(x) => m.update((d) => void (d.control[k][i] = x))} />
                ))}
              </div>
            </Field>
          ))}
        </Section>

        <Section title="Getting MIDI into your DAW or VCV Rack">
          <div className="grid gap-3 text-xs leading-relaxed text-muted-foreground">
            <p>
              This app sends to a MIDI <span className="text-foreground">output</span>. Your DAW listens on an{" "}
              <span className="text-foreground">input</span>. To connect the two you need a <span className="text-foreground">loopback port</span>: a
              virtual cable where anything sent to its output comes out of its input.
            </p>
            <ol className="grid list-decimal gap-1.5 pl-4">
              <li>Create a loopback port. For example, a loopback pair in Windows MIDI Services, or a port in loopMIDI.</li>
              <li>Choose it here as the output.</li>
              <li>In the DAW, enable the same port as a MIDI input. Use the other side of the pair if your loopback comes as A/B.</li>
              <li>
                Press <span className="text-foreground">Test note</span>. The DAW's MIDI activity light should flash.
              </li>
            </ol>
            <p>
              Not every virtual port is a loopback. Bome virtual ports only pass MIDI through while Bome MIDI Translator is running and routing them.
              If the test note never arrives, that's the likely reason.
            </p>
          </div>
        </Section>
      </div>
    </>
  );
}
