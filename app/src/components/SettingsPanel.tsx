import { useEffect, useState } from "react";
import { RefreshCw, RotateCcw } from "lucide-react";
import { Button } from "@/components/ui/button";
import { Input } from "@/components/ui/input";
import { Select, SelectContent, SelectItem, SelectTrigger, SelectValue } from "@/components/ui/select";
import { Field, NumberInput, Section } from "@/components/fields";
import type { Mikro } from "@/hooks/useMikro";
import { api } from "@/lib/api";

export function SettingsPanel({ m }: { m: Mikro }) {
  const c = m.draft!;
  const [ports, setPorts] = useState<string[]>([]);
  const refresh = () => api.midiPorts().then(setPorts);
  useEffect(() => {
    refresh();
  }, []);
  const exact = ports.find((p) => p === c.midi.port);

  return (
    <div className="grid gap-4 lg:grid-cols-2">
      <Section
        title="MIDI output"
        description="Pads, strip, encoder and CC/note bindings go to this port. Use a virtual port (loopMIDI, Bome, Windows MIDI Services loopback) and pick it as an input in your DAW."
      >
        <div className="grid gap-4">
          <Field label="Port">
            <div className="flex gap-2">
              <Select value={exact ?? ""} onValueChange={(v) => m.update((d) => void (d.midi.port = v))}>
                <SelectTrigger className="h-8 flex-1">
                  <SelectValue placeholder={c.midi.port ? `matches "${c.midi.port}"` : "Choose a port"} />
                </SelectTrigger>
                <SelectContent>
                  {ports.length === 0 && <div className="px-2 py-1.5 text-xs text-muted-foreground">No MIDI outputs found</div>}
                  {ports.map((p) => (
                    <SelectItem key={p} value={p}>{p}</SelectItem>
                  ))}
                </SelectContent>
              </Select>
              <Button variant="outline" size="icon" className="size-8" onClick={refresh} aria-label="Refresh ports">
                <RefreshCw className="size-3.5" />
              </Button>
            </div>
          </Field>
          <Field label="Name match" hint="Any port whose name contains this text (case-insensitive). Survives port renumbering.">
            <Input className="h-8" value={c.midi.port} onChange={(e) => m.update((d) => void (d.midi.port = e.target.value))} />
          </Field>
          <Field label="Channel" className="w-28">
            <NumberInput value={c.midi.channel} min={1} max={16} onChange={(v) => m.update((d) => void (d.midi.channel = v))} />
          </Field>
          <p className="text-xs text-muted-foreground">
            Status: {m.status?.midi_port ? <span className="text-foreground">connected to {m.status.midi_port}</span> : m.status?.midi_error ?? "—"}
          </p>
        </div>
      </Section>

      <div className="grid content-start gap-4">
        <Section
          title="LED values"
          description="Raw values sent to the hardware (0–127). How the Mikro turns these into colour and brightness isn't fully decoded yet, so they're tunable here."
        >
          <div className="grid grid-cols-3 gap-3">
            <Field label="Button off"><NumberInput value={c.leds.button_off} min={0} max={127} onChange={(v) => m.update((d) => void (d.leds.button_off = v))} /></Field>
            <Field label="Button bound"><NumberInput value={c.leds.button_bound} min={0} max={127} onChange={(v) => m.update((d) => void (d.leds.button_bound = v))} /></Field>
            <Field label="Button pressed"><NumberInput value={c.leds.button_on} min={0} max={127} onChange={(v) => m.update((d) => void (d.leds.button_on = v))} /></Field>
            <Field label="Pad idle"><NumberInput value={c.leds.pad_idle} min={0} max={127} onChange={(v) => m.update((d) => void (d.leds.pad_idle = v))} /></Field>
            <Field label="Strip position"><NumberInput value={c.leds.strip_on} min={0} max={127} onChange={(v) => m.update((d) => void (d.leds.strip_on = v))} /></Field>
            <Field label="Strip centre"><NumberInput value={c.leds.strip_idle} min={0} max={127} onChange={(v) => m.update((d) => void (d.leds.strip_idle = v))} /></Field>
          </div>
          <Field label="Pad hit, soft → hard" className="mt-3">
            <div className="grid grid-cols-4 gap-2">
              {c.leds.pad_levels.map((lv, i) => (
                <NumberInput key={i} aria-label={`Pad level ${i + 1}`} value={lv} min={0} max={127} onChange={(v) => m.update((d) => void (d.leds.pad_levels[i] = v))} />
              ))}
            </div>
          </Field>
        </Section>

        <Section title="Config file" description="Plain TOML. You can edit it by hand; the app reloads it when it changes.">
          <code className="block break-all rounded-md bg-muted px-2 py-1.5 font-mono text-[11px]">{m.status?.config_path}</code>
          <div className="mt-3 flex gap-2">
            <Button variant="outline" size="sm" onClick={m.resetDefaults}>
              <RotateCcw className="size-3.5" /> Load defaults
            </Button>
            <span className="self-center text-xs text-muted-foreground">Applies only after Save.</span>
          </div>
        </Section>
      </div>
    </div>
  );
}
