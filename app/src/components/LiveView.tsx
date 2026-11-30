import { Trash2 } from "lucide-react";
import { Button } from "@/components/ui/button";
import { ScrollArea } from "@/components/ui/scroll-area";
import { Section } from "@/components/fields";
import type { Mikro } from "@/hooks/useMikro";
import { BUTTON_GROUPS, bitSet, label, noteName, padNumber } from "@/lib/format";
import { cn } from "@/lib/utils";

export function LiveView({ m }: { m: Mikro }) {
  const { snapshot: s, controls, draft } = m;
  const bitOf = (name: string) => controls?.buttons.indexOf(name) ?? -1;
  const layer = s.shift ? draft?.bindings_shift : draft?.bindings;

  return (
    <div className="grid gap-4 lg:grid-cols-[minmax(0,1fr)_320px]">
      <div className="grid gap-4">
        <Section title="Pads" description="Pressure live, outlined while a note is held. Pad 1 is bottom-left.">
          <div className="grid max-w-[420px] grid-cols-4 gap-2">
            {Array.from({ length: 16 }, (_, k) => {
              // Render top row first: idx is row-major from the top-left.
              const idx = k;
              const n = padNumber(idx);
              const v = s.pads[idx] ?? 0;
              const on = s.pads_on[idx];
              const note = draft?.pads.notes[n - 1];
              return (
                <div
                  key={idx}
                  className={cn(
                    "relative aspect-square overflow-hidden rounded-md border bg-muted/40 transition-colors",
                    on && "border-foreground ring-1 ring-foreground",
                  )}
                >
                  <div
                    className="absolute inset-x-0 bottom-0 bg-foreground/80 transition-[height] duration-75"
                    style={{ height: `${(v / 4095) * 100}%` }}
                  />
                  <div className="relative flex h-full flex-col justify-between p-1.5 text-[11px] mix-blend-difference text-white">
                    <span className="font-semibold">{n}</span>
                    <span className="tabular-nums opacity-80">{note !== undefined ? noteName(note) : ""}</span>
                  </div>
                </div>
              );
            })}
          </div>
        </Section>

        <Section
          title="Buttons"
          description={s.shift ? "SHIFT held: showing the shift layer." : "Lit while pressed. A dot means the button has a binding in the current layer."}
        >
          <div className="grid gap-3 sm:grid-cols-2 xl:grid-cols-3">
            {BUTTON_GROUPS.map((g) => (
              <div key={g.title}>
                <div className="mb-1.5 text-[11px] font-medium uppercase tracking-wide text-muted-foreground">{g.title}</div>
                <div className="flex flex-wrap gap-1.5">
                  {g.items.map((name) => {
                    const bit = bitOf(name);
                    const down = bit >= 0 && bitSet(s.buttons, bit);
                    const bound = !!layer?.[name];
                    return (
                      <span
                        key={name}
                        className={cn(
                          "inline-flex h-7 items-center gap-1.5 rounded-md border px-2 text-xs transition-colors",
                          down ? "border-foreground bg-foreground text-background" : "bg-background",
                          name === "shift" && s.shift && "border-foreground bg-foreground text-background",
                        )}
                      >
                        {bound && <span className={cn("size-1.5 rounded-full", down ? "bg-background" : "bg-foreground/60")} />}
                        {label(name)}
                      </span>
                    );
                  })}
                </div>
              </div>
            ))}
          </div>
        </Section>
      </div>

      <div className="grid content-start gap-4">
        <Section title="Touch strip">
          <div className="relative h-3 rounded-full bg-muted">
            {s.strip > 0 && (
              <div
                className="absolute top-1/2 size-4 -translate-x-1/2 -translate-y-1/2 rounded-full bg-foreground"
                style={{ left: `${((s.strip - 1) / 199) * 100}%` }}
              />
            )}
          </div>
          <div className="mt-2 flex justify-between text-xs text-muted-foreground tabular-nums">
            <span>{s.strip > 0 ? `position ${s.strip}` : "not touched"}</span>
            <span>{draft?.strip.mode.replace("_", " ")}</span>
          </div>
        </Section>

        <Section title="Encoder">
          <div className="flex items-baseline justify-between">
            <span className="text-3xl font-semibold tabular-nums">{s.encoder > 0 ? `+${s.encoder}` : s.encoder}</span>
            <span className="text-xs text-muted-foreground">detents since start</span>
          </div>
        </Section>

        <Section
          title="Activity"
          description="Bindings as they fire."
          className="flex min-h-0 flex-col"
        >
          <div className="mb-2 flex justify-end">
            <Button variant="ghost" size="sm" className="h-7 px-2 text-xs" onClick={m.clearLog} disabled={!m.log.length}>
              <Trash2 className="size-3.5" /> Clear
            </Button>
          </div>
          <ScrollArea className="h-64 rounded-md border bg-muted/30">
            <ul className="p-2 font-mono text-[11px] leading-5">
              {m.log.length === 0 && <li className="text-muted-foreground">Press something on the Mikro.</li>}
              {m.log.map((e) => (
                <li key={e.id} className="flex gap-2">
                  <span className="shrink-0 text-muted-foreground">{e.time}</span>
                  <span className="truncate">{e.text}</span>
                </li>
              ))}
            </ul>
          </ScrollArea>
        </Section>
      </div>
    </div>
  );
}
