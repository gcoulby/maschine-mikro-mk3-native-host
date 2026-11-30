import { useEffect, useState } from "react";
import { Button } from "@/components/ui/button";
import { Field, NumberInput, PageHeader, Section } from "@/components/fields";
import { Select, SelectContent, SelectItem, SelectTrigger } from "@/components/ui/select";
import { api } from "@/lib/api";
import { PAD_COLOURS } from "@/lib/format";
import type { Mikro } from "@/hooks/useMikro";
import type { Config } from "@/lib/types";

type LedKey = Exclude<keyof Config["leds"], "pad_levels" | "group_colours" | "pad_brightness">;

function ColourTest() {
  const [base, setBase] = useState<number | null>(null);
  const [bright, setBright] = useState(3);
  useEffect(() => {
    api.ledTest(base, bright);
  }, [base, bright]);
  useEffect(() => () => void api.ledTest(null), []);
  return (
    <Section
      title="Colour test"
      description="Shows 16 different LED values on the pads so we can learn which value makes which colour. Note the colour of each pad, bottom-left = pad 1."
      className="xl:col-span-2"
    >
      <div className="flex flex-wrap items-center gap-2">
        <Button size="sm" variant={base === 0 ? "default" : "outline"} onClick={() => setBase(0)}>Values 0–63</Button>
        <Button size="sm" variant={base === 64 ? "default" : "outline"} onClick={() => setBase(64)}>Values 64–127</Button>
        <span className="ml-3 text-xs text-muted-foreground">Brightness step</span>
        {[0, 1, 2, 3].map((b) => (
          <Button key={b} size="sm" variant={bright === b ? "default" : "outline"} className="w-8 px-0" onClick={() => setBright(b)}>{b}</Button>
        ))}
        <Button size="sm" variant="ghost" className="ml-auto" onClick={() => setBase(null)} disabled={base === null}>Stop test</Button>
      </div>
      {base !== null && (
        <div className="mt-4 grid max-w-sm grid-cols-4 gap-1.5">
          {[12, 13, 14, 15, 8, 9, 10, 11, 4, 5, 6, 7, 0, 1, 2, 3].map((n) => (
            <div key={n} className="rounded-md border p-2 text-center">
              <div className="text-[10px] text-muted-foreground">Pad {n + 1}</div>
              <div className="font-mono text-sm tabular-nums">{Math.min(127, base + n * 4 + bright)}</div>
            </div>
          ))}
        </div>
      )}
    </Section>
  );
}

export function LightsPage({ m }: { m: Mikro }) {
  const l = m.config!.leds;
  const num = (k: LedKey, label: string) => (
    <Field label={label}>
      <NumberInput value={l[k]} min={0} max={127} onChange={(v) => m.update((d) => void (d.leds[k] = v))} />
    </Field>
  );
  return (
    <>
      <PageHeader title="Lights" description="Brightness of the button, pad and strip LEDs. Changes show on the Mikro straight away." />
      <div className="grid gap-4 xl:grid-cols-2">
        <Section title="Buttons">
          <div className="grid grid-cols-3 gap-3">
            {num("button_off", "Unbound")}
            {num("button_bound", "Has a binding")}
            {num("button_on", "Pressed")}
          </div>
        </Section>
        <Section title="Touch strip">
          <div className="grid grid-cols-3 gap-3">
            {num("strip_idle", "Centre mark")}
            {num("strip_on", "Finger position")}
          </div>
        </Section>
        <Section title="Pads" description="LED value = colour × 4 + brightness (confirmed with the colour test below).">
          <div className="grid gap-3">
            <Field label="Group colours">
              <div className="grid grid-cols-4 gap-2 sm:grid-cols-8">
                {l.group_colours.map((c, i) => (
                  <Select key={i} value={String(c)} onValueChange={(v) => m.update((d) => void (d.leds.group_colours[i] = Number(v)))}>
                    <SelectTrigger className="h-8 gap-1 px-2 text-xs">
                      <span className="size-3 shrink-0 rounded-sm" style={{ background: PAD_COLOURS[c]?.css }} />
                      <span>{"ABCDEFGH"[i]}</span>
                    </SelectTrigger>
                    <SelectContent>
                      {PAD_COLOURS.map((p, k) => (
                        <SelectItem key={k} value={String(k)}>
                          <span className="mr-2 inline-block size-3 rounded-sm align-middle" style={{ background: p.css }} />
                          {p.name}
                        </SelectItem>
                      ))}
                    </SelectContent>
                  </Select>
                ))}
              </div>
            </Field>
            <Field label="Brightness steps (0–3): dim, medium, bright">
              <div className="grid grid-cols-3 gap-2">
                {l.pad_brightness.map((b, i) => (
                  <NumberInput key={i} value={b} min={0} max={3} onChange={(v) => m.update((d) => void (d.leds.pad_brightness[i] = v))} />
                ))}
              </div>
            </Field>
            <p className="text-[11px] leading-relaxed text-muted-foreground">
              Pads use the focused group's colour. When pads are transposed (or the keyboard root moves), they change colour by octave:
              green at the normal pitch, yellow / orange / red going up, cyan / blue / violet going down. The step playhead and played notes flash white.
            </p>
            <Field label="Unused (legacy raw values)" className="hidden">
              <div className="grid grid-cols-4 gap-2">
                {l.pad_levels.map((lv, i) => (
                  <NumberInput
                    key={i}
                    aria-label={`Pad level ${i + 1}`}
                    value={lv}
                    min={0}
                    max={127}
                    onChange={(v) => m.update((d) => void (d.leds.pad_levels[i] = v))}
                  />
                ))}
              </div>
            </Field>
          </div>
        </Section>
        <ColourTest />
        <Section title="About these values">
          <p className="text-xs leading-relaxed text-muted-foreground">
            Values run 0–127 and go to the hardware unchanged. Pads use colour × 4 + brightness (colours 0–16, brightness 0–3, values 68–127 show yellow). Button and strip values
            are not confirmed yet (see <span className="font-mono">docs/protocol.md</span> §3.2). 0 is off.
          </p>
        </Section>
      </div>
    </>
  );
}
