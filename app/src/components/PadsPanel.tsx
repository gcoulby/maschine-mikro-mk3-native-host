import { useState } from "react";
import { Button } from "@/components/ui/button";
import { Slider } from "@/components/ui/slider";
import { Switch } from "@/components/ui/switch";
import { Field, NumberInput, Section } from "@/components/fields";
import type { Mikro } from "@/hooks/useMikro";
import { noteName } from "@/lib/format";

function CurvePreview({ gamma, min, max }: { gamma: number; min: number; max: number }) {
  const W = 220, H = 140, pad = 8;
  const pts = Array.from({ length: 41 }, (_, i) => {
    const x = i / 40;
    const v = min + Math.pow(x, gamma) * (max - min);
    return `${pad + x * (W - 2 * pad)},${H - pad - (v / 127) * (H - 2 * pad)}`;
  });
  return (
    <svg viewBox={`0 0 ${W} ${H}`} className="h-36 w-full rounded-md border bg-muted/30" aria-label="Velocity curve">
      <line x1={pad} y1={H - pad} x2={W - pad} y2={pad} className="stroke-muted-foreground/30" strokeDasharray="3 3" />
      <polyline points={pts.join(" ")} fill="none" className="stroke-foreground" strokeWidth={2} />
      <text x={pad + 2} y={pad + 10} className="fill-muted-foreground text-[9px]">velocity</text>
      <text x={W - pad - 2} y={H - pad - 4} textAnchor="end" className="fill-muted-foreground text-[9px]">pressure</text>
    </svg>
  );
}

export function PadsPanel({ m }: { m: Mikro }) {
  const c = m.draft!;
  const p = c.pads;
  const [base, setBase] = useState(p.notes[0] ?? 36);

  return (
    <div className="grid gap-4 xl:grid-cols-2">
      <Section title="Note map" description="Pad 1 is bottom-left; the grid is laid out like the hardware.">
        <div className="grid max-w-md grid-cols-4 gap-2">
          {[3, 2, 1, 0].flatMap((row) =>
            [0, 1, 2, 3].map((col) => {
              const n = row * 4 + col + 1;
              return (
                <div key={n} className="rounded-md border p-2">
                  <div className="mb-1 flex items-center justify-between text-[11px] text-muted-foreground">
                    <span>Pad {n}</span>
                    <span className="tabular-nums">{noteName(p.notes[n - 1])}</span>
                  </div>
                  <NumberInput
                    aria-label={`Pad ${n} note`}
                    value={p.notes[n - 1]}
                    min={0}
                    max={127}
                    onChange={(v) => m.update((d) => void (d.pads.notes[n - 1] = v))}
                  />
                </div>
              );
            }),
          )}
        </div>
        <div className="mt-4 flex items-end gap-2">
          <Field label="Chromatic from" className="w-32">
            <NumberInput value={base} min={0} max={112} onChange={setBase} />
          </Field>
          <Button
            variant="outline"
            size="sm"
            onClick={() => m.update((d) => void (d.pads.notes = Array.from({ length: 16 }, (_, i) => Math.min(127, base + i))))}
          >
            Fill {noteName(base)} – {noteName(Math.min(127, base + 15))}
          </Button>
        </div>
      </Section>

      <div className="grid content-start gap-4">
        <Section title="Sensitivity" description="Raw pressure is 0–4095. Two pads on this unit rest at about 5–40, so keep the start threshold well above that.">
          <div className="grid gap-5">
            <Field label={`Note starts at ${p.on_threshold}`}>
              <Slider
                min={50}
                max={1500}
                step={10}
                value={[p.on_threshold]}
                onValueChange={([v]) =>
                  m.update((d) => {
                    d.pads.on_threshold = v;
                    if (d.pads.off_threshold >= v) d.pads.off_threshold = Math.max(10, v - 40);
                  })
                }
              />
            </Field>
            <Field label={`Note ends below ${p.off_threshold}`} hint="Lower than the start threshold so notes don't flutter at the edge.">
              <Slider
                min={10}
                max={Math.max(20, p.on_threshold - 10)}
                step={5}
                value={[p.off_threshold]}
                onValueChange={([v]) => m.update((d) => void (d.pads.off_threshold = v))}
              />
            </Field>
          </div>
        </Section>

        <Section title="Velocity" description="How hit pressure maps to MIDI velocity.">
          <div className="grid gap-4 sm:grid-cols-[1fr_220px]">
            <div className="grid content-start gap-4">
              <Field label={`Curve ${p.velocity_curve.toFixed(2)}`} hint="Below 1 = softer hits play louder. Above 1 = you have to hit harder.">
                <Slider
                  min={0.25}
                  max={3}
                  step={0.05}
                  value={[p.velocity_curve]}
                  onValueChange={([v]) => m.update((d) => void (d.pads.velocity_curve = v))}
                />
              </Field>
              <div className="grid grid-cols-2 gap-3">
                <Field label="Min velocity">
                  <NumberInput value={p.velocity_min} min={1} max={127} onChange={(v) => m.update((d) => void (d.pads.velocity_min = v))} />
                </Field>
                <Field label="Max velocity">
                  <NumberInput value={p.velocity_max} min={1} max={127} onChange={(v) => m.update((d) => void (d.pads.velocity_max = v))} />
                </Field>
              </div>
              <Field label="Peak window (ms)" hint="0 = use the first reading (lowest latency). Raise it if hits feel inconsistent.">
                <NumberInput value={p.velocity_window_ms} min={0} max={50} onChange={(v) => m.update((d) => void (d.pads.velocity_window_ms = v))} />
              </Field>
            </div>
            <CurvePreview gamma={p.velocity_curve} min={p.velocity_min} max={p.velocity_max} />
          </div>
          <div className="mt-4 flex items-center justify-between rounded-md border p-3">
            <div>
              <div className="text-sm font-medium">Polyphonic aftertouch</div>
              <div className="text-xs text-muted-foreground">Send pressure changes while a pad is held.</div>
            </div>
            <Switch checked={p.aftertouch} onCheckedChange={(v) => m.update((d) => void (d.pads.aftertouch = v))} />
          </div>
        </Section>
      </div>
    </div>
  );
}
