import { Field, NumberInput, PageHeader, Section } from "@/components/fields";
import type { Mikro } from "@/hooks/useMikro";
import type { Config } from "@/lib/types";

type LedKey = Exclude<keyof Config["leds"], "pad_levels">;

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
        <Section title="Pads" description="Pads light up according to how hard they're hit.">
          <div className="grid gap-3">
            <div className="grid grid-cols-3 gap-3">{num("pad_idle", "At rest")}</div>
            <Field label="When hit, soft → hard">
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
        <Section title="About these values">
          <p className="text-xs leading-relaxed text-muted-foreground">
            Values run 0–127 and go to the hardware unchanged. How the Mikro turns them into colour and brightness hasn't been fully worked out yet
            (see <span className="font-mono">docs/protocol.md</span> §3.2), so they can be tuned by hand. 0 is off.
          </p>
        </Section>
      </div>
    </>
  );
}
