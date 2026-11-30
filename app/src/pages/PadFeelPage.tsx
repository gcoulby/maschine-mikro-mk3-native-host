import { Slider } from "@/components/ui/slider";
import { Switch } from "@/components/ui/switch";
import { Field, NumberInput, PageHeader, Section } from "@/components/fields";
import type { Mikro } from "@/hooks/useMikro";
import type { LastHit } from "@/lib/types";

const PAD_MAX = 4095;
const METER_MAX = 1500;

/** Live pressure of the hardest-pressed pad against the two thresholds. */
function ThresholdMeter({ value, on, off }: { value: number; on: number; off: number }) {
  const pct = (v: number) => `${(Math.min(v, METER_MAX) / METER_MAX) * 100}%`;
  return (
    <div className="grid gap-1.5">
      <div className="relative h-5 overflow-hidden rounded-md border bg-muted/40">
        <div className="absolute inset-y-0 left-0 bg-foreground/70 transition-[width] duration-75" style={{ width: pct(value) }} />
        <div className="absolute inset-y-0 w-px bg-amber-500" style={{ left: pct(off) }} title="Note ends" />
        <div className="absolute inset-y-0 w-0.5 bg-emerald-500" style={{ left: pct(on) }} title="Note starts" />
      </div>
      <div className="flex justify-between text-[11px] text-muted-foreground tabular-nums">
        <span>
          Pressing now: <span className="text-foreground">{value}</span>
        </span>
        <span className="flex gap-3">
          <span className="flex items-center gap-1"><span className="size-2 rounded-full bg-amber-500" /> ends {off}</span>
          <span className="flex items-center gap-1"><span className="size-2 rounded-full bg-emerald-500" /> starts {on}</span>
        </span>
      </div>
    </div>
  );
}

function CurvePreview({ gamma, min, max, on, hit }: { gamma: number; min: number; max: number; on: number; hit: LastHit | null }) {
  const W = 260, H = 170, pad = 14;
  const px = (x: number) => pad + x * (W - 2 * pad);
  const py = (v: number) => H - pad - (v / 127) * (H - 2 * pad);
  const pts = Array.from({ length: 41 }, (_, i) => {
    const x = i / 40;
    return `${px(x)},${py(min + Math.pow(x, gamma) * (max - min))}`;
  });
  const hx = hit ? Math.min(1, Math.max(0, (hit.peak - on) / (PAD_MAX - on))) : 0;
  return (
    <svg viewBox={`0 0 ${W} ${H}`} className="w-full rounded-md border bg-muted/30" aria-label="Velocity curve">
      <line x1={px(0)} y1={py(0)} x2={px(1)} y2={py(127)} className="stroke-muted-foreground/30" strokeDasharray="3 3" />
      <polyline points={pts.join(" ")} fill="none" className="stroke-foreground" strokeWidth={2} />
      {hit && (
        <>
          <line x1={px(hx)} y1={py(0)} x2={px(hx)} y2={py(hit.velocity)} className="stroke-emerald-500/60" strokeDasharray="2 2" />
          <circle cx={px(hx)} cy={py(hit.velocity)} r={4} className="fill-emerald-500" />
        </>
      )}
      <text x={pad} y={pad - 3} className="fill-muted-foreground text-[9px]">velocity</text>
      <text x={W - pad} y={H - 3} textAnchor="end" className="fill-muted-foreground text-[9px]">how hard</text>
    </svg>
  );
}

export function PadFeelPage({ m }: { m: Mikro }) {
  const p = m.config!.pads;
  const hit = m.snapshot.last_hit;
  const pressing = Math.max(...m.snapshot.pads);

  return (
    <>
      <PageHeader title="Pad feel" description="How pressure turns into notes and velocity. Hit some pads while you adjust." />
      <div className="grid gap-4 xl:grid-cols-2">
        <Section
          title="Sensitivity"
          description="Pressure runs 0–4095. Some pads rest a little above zero, so start notes well above that or they'll trigger on their own."
        >
          <div className="grid gap-5">
            <ThresholdMeter value={pressing} on={p.on_threshold} off={p.off_threshold} />
            <Field label={`A note starts at ${p.on_threshold}`}>
              <Slider
                min={50}
                max={METER_MAX}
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
            <Field label={`It ends below ${p.off_threshold}`} hint="Keep this lower than the start so notes don't stutter at the edge.">
              <Slider
                min={10}
                max={Math.max(20, p.on_threshold - 10)}
                step={5}
                value={[p.off_threshold]}
                onValueChange={([v]) => m.update((d) => void (d.pads.off_threshold = v))}
              />
            </Field>
            <div className="flex items-center justify-between rounded-md border p-3">
              <div>
                <div className="text-sm font-medium">Polyphonic aftertouch</div>
                <div className="text-xs text-muted-foreground">Keep sending pressure while a pad is held.</div>
              </div>
              <Switch checked={p.aftertouch} onCheckedChange={(v) => m.update((d) => void (d.pads.aftertouch = v))} />
            </div>
          </div>
        </Section>

        <Section title="Velocity" description="How hard you hit, mapped to MIDI velocity. The green dot is your last hit.">
          <div className="grid gap-4 sm:grid-cols-[1fr_260px]">
            <div className="grid content-start gap-4">
              <Field label={`Curve ${p.velocity_curve.toFixed(2)}`} hint="Left: soft hits play louder. Right: you have to hit harder.">
                <Slider min={0.25} max={3} step={0.05} value={[p.velocity_curve]} onValueChange={([v]) => m.update((d) => void (d.pads.velocity_curve = v))} />
              </Field>
              <div className="grid grid-cols-2 gap-3">
                <Field label="Softest">
                  <NumberInput value={p.velocity_min} min={1} max={127} onChange={(v) => m.update((d) => void (d.pads.velocity_min = v))} />
                </Field>
                <Field label="Hardest">
                  <NumberInput value={p.velocity_max} min={1} max={127} onChange={(v) => m.update((d) => void (d.pads.velocity_max = v))} />
                </Field>
              </div>
              <Field label="Peak window (ms)" hint="0 uses the first reading, for the lowest latency. Raise it a little if hits feel inconsistent.">
                <NumberInput value={p.velocity_window_ms} min={0} max={50} onChange={(v) => m.update((d) => void (d.pads.velocity_window_ms = v))} />
              </Field>
            </div>
            <div className="grid content-start gap-2">
              <CurvePreview gamma={p.velocity_curve} min={p.velocity_min} max={p.velocity_max} on={p.on_threshold} hit={hit} />
              <p className="text-center text-[11px] text-muted-foreground tabular-nums">
                {hit ? `Pad ${hit.pad}: pressure ${hit.peak} → velocity ${hit.velocity}` : "Hit a pad to see where it lands."}
              </p>
            </div>
          </div>
        </Section>
      </div>
    </>
  );
}
