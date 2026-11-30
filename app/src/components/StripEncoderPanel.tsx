import { Select, SelectContent, SelectItem, SelectTrigger, SelectValue } from "@/components/ui/select";
import { Field, NumberInput, Section } from "@/components/fields";
import type { Mikro } from "@/hooks/useMikro";
import type { EncoderMode, StripMode } from "@/lib/types";

export function StripEncoderPanel({ m }: { m: Mikro }) {
  const c = m.draft!;
  return (
    <div className="grid gap-4 lg:grid-cols-2">
      <Section title="Touch strip" description="Position 1–200 from the hardware.">
        <div className="grid gap-4 sm:grid-cols-2">
          <Field label="Mode">
            <Select value={c.strip.mode} onValueChange={(v: StripMode) => m.update((d) => void (d.strip.mode = v))}>
              <SelectTrigger className="h-8">
                <SelectValue />
              </SelectTrigger>
              <SelectContent>
                <SelectItem value="pitch_bend">Pitch bend (springs back)</SelectItem>
                <SelectItem value="cc">Control change (holds value)</SelectItem>
                <SelectItem value="off">Off</SelectItem>
              </SelectContent>
            </Select>
          </Field>
          {c.strip.mode === "cc" && (
            <Field label="CC number" hint="CC 1 = mod wheel.">
              <NumberInput value={c.strip.cc} min={0} max={127} onChange={(v) => m.update((d) => void (d.strip.cc = v))} />
            </Field>
          )}
        </div>
      </Section>

      <Section title="Encoder" description="The big knob. Push is bound like a button on the Controls tab.">
        <div className="grid gap-4 sm:grid-cols-2">
          <Field label="Mode">
            <Select value={c.encoder.mode} onValueChange={(v: EncoderMode) => m.update((d) => void (d.encoder.mode = v))}>
              <SelectTrigger className="h-8">
                <SelectValue />
              </SelectTrigger>
              <SelectContent>
                <SelectItem value="cc_relative">Relative CC (64 ± steps)</SelectItem>
                <SelectItem value="bindings">Bindings (one tap per detent)</SelectItem>
                <SelectItem value="off">Off</SelectItem>
              </SelectContent>
            </Select>
          </Field>
          {c.encoder.mode === "cc_relative" && (
            <Field label="CC number" hint="Set your DAW's control to relative (binary offset).">
              <NumberInput value={c.encoder.cc} min={0} max={127} onChange={(v) => m.update((d) => void (d.encoder.cc = v))} />
            </Field>
          )}
        </div>
        <p className="mt-3 text-xs text-muted-foreground">
          With SHIFT held, the "Encoder ↻ / ↺" SHIFT bindings take over if any are set (defaults: Right / Left arrow).
        </p>
      </Section>
    </div>
  );
}
