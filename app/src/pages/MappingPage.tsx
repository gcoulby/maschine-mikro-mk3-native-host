import { useEffect, useRef, useState, type ReactNode } from "react";
import { MousePointerClick } from "lucide-react";
import { Button } from "@/components/ui/button";
import { Select, SelectContent, SelectItem, SelectTrigger, SelectValue } from "@/components/ui/select";
import { Switch } from "@/components/ui/switch";
import { ActionEditor } from "@/components/ActionEditor";
import { Field, NumberInput, PageHeader, Section } from "@/components/fields";
import type { Mikro } from "@/hooks/useMikro";
import { bitSet, describeAction, label, noteName, padNumber } from "@/lib/format";
import type { Action, EncoderMode, StripFn } from "@/lib/types";
import { cn } from "@/lib/utils";

export type Selection =
  | { kind: "button"; name: string }
  | { kind: "pad"; n: number } // 1..16, bottom-left first
  | { kind: "strip" }
  | { kind: "encoder" };

type Layer = "bindings" | "bindings_shift";

const same = (a: Selection | null, b: Selection) =>
  !!a && a.kind === b.kind && (a.kind !== "button" || a.name === (b as { name: string }).name) && (a.kind !== "pad" || a.n === (b as { n: number }).n);

// ---------------------------------------------------------------------------
// Device layout (schematic, grouped like the hardware)

function Ctl({ name, m, layer, selected, onSelect, className, compact }: {
  name: string;
  compact?: boolean;
  m: Mikro;
  layer: Layer;
  selected: Selection | null;
  onSelect: (s: Selection) => void;
  className?: string;
}) {
  const bit = m.controls?.buttons.indexOf(name) ?? -1;
  const down = bit >= 0 && bitSet(m.snapshot.buttons, bit);
  const sel: Selection = { kind: "button", name };
  const summary = name === "shift" ? "layer" : describeAction(m.config?.[layer][name]);
  return (
    <button
      type="button"
      onClick={() => onSelect(sel)}
      title={summary ? `${label(name)}: ${summary}` : label(name)}
      className={cn(
        "flex min-w-0 flex-col items-center justify-center rounded-md border px-1 text-center transition-colors",
        compact ? "h-full" : "h-10",
        down ? "border-foreground bg-foreground text-background" : "bg-background hover:bg-accent",
        same(selected, sel) && "ring-2 ring-primary ring-offset-1 ring-offset-card",
        className,
      )}
    >
      <span className="w-full truncate text-[10px] font-semibold uppercase tracking-wide">{label(name)}</span>
      {!compact && <span className={cn("w-full truncate font-mono text-[9px]", down ? "text-background/70" : "text-muted-foreground", !summary && "opacity-40")}>
        {summary || "—"}
      </span>}
    </button>
  );
}

function DeviceMap({ m, layer, selected, onSelect }: {
  m: Mikro;
  layer: Layer;
  selected: Selection | null;
  onSelect: (s: Selection) => void;
}) {
  const s = m.snapshot;
  const c = m.config!;
  const C = (name: string, compact?: boolean) => (
    <Ctl key={name} name={name} m={m} layer={layer} selected={selected} onSelect={onSelect} compact={compact} />
  );
  const row4 = (names: string[]) => <div className="grid grid-cols-4 gap-1.5">{names.map((n) => C(n))}</div>;

  return (
    <div className="flex flex-wrap gap-5">
      {/* Left half: browse, encoder, strip, transport */}
      <div className="grid w-[280px] content-start gap-1.5">
        <div className="mb-1 grid grid-cols-[1fr_auto] items-center gap-3">
          <div className="flex h-12 items-center justify-center rounded-md border bg-muted/50 font-mono text-[10px] tracking-widest text-muted-foreground">
            128 × 32
          </div>
          <button
            type="button"
            onClick={() => onSelect({ kind: "encoder" })}
            title="Encoder"
            className={cn(
              "relative grid size-12 place-items-center rounded-full border-2 bg-background transition-colors hover:bg-accent",
              same(selected, { kind: "encoder" }) && "ring-2 ring-primary ring-offset-1 ring-offset-card",
              m.controls && bitSet(s.buttons, m.controls.buttons.indexOf("encoder_push")) && "bg-foreground",
            )}
          >
            <span
              className="absolute top-1 h-3 w-0.5 rounded bg-foreground"
              style={{ transform: `rotate(${(s.encoder % 16) * 22.5}deg)`, transformOrigin: "50% 19px" }}
            />
          </button>
        </div>
        <div className="grid grid-cols-5 gap-1.5">
          {["maschine", "favorites", "search", "plugin", "sample"].map((n) => C(n))}
        </div>
        <div className="grid grid-cols-5 gap-1.5">
          {["volume", "swing", "tempo", "left", "right"].map((n) => C(n))}
        </div>
        <div className="mt-2">{row4(["pitch", "mod", "perform", "notes"])}</div>
        <button
          type="button"
          onClick={() => onSelect({ kind: "strip" })}
          title="Touch strip"
          className={cn(
            "relative h-6 rounded-full border bg-muted/50 transition-colors hover:bg-accent",
            same(selected, { kind: "strip" }) && "ring-2 ring-primary ring-offset-1 ring-offset-card",
          )}
        >
          {s.strip > 0 && (
            <span className="absolute top-1/2 size-4 -translate-x-1/2 -translate-y-1/2 rounded-full bg-foreground" style={{ left: `${((s.strip - 1) / 199) * 92 + 4}%` }} />
          )}
          <span className="font-mono text-[9px] text-muted-foreground">{s.strip > 0 ? "" : STRIP_LABEL[m.session?.strip ?? "pitch"]}</span>
        </button>
        <div className="mt-2 grid gap-1.5">
          {row4(["restart", "erase", "tap", "follow"])}
          {row4(["group", "auto", "lock", "note_repeat"])}
          {row4(["play", "rec", "stop", "shift"])}
        </div>
      </div>

      {/* Right half: pad modes, pad functions, pads */}
      <div className="grid w-[322px] content-start gap-1.5">
        <div className="grid grid-cols-5 gap-1.5">
          {["fixed_vel", "pad_mode", "keyboard", "chords", "step"].map((n) => C(n))}
        </div>
        <div className="flex gap-2">
          <div className="grid h-[258px] w-[56px] shrink-0 grid-rows-8 gap-1.5">
            {["scene", "pattern", "events", "variation", "duplicate", "select", "solo", "mute"].map((n) => C(n, true))}
          </div>
          <div className="grid grid-cols-4 gap-1.5">
            {Array.from({ length: 16 }, (_, idx) => {
              // idx is row-major from the top-left; pad numbers start bottom-left.
              const n = padNumber(idx);
              const v = s.pads[idx] ?? 0;
              const sel: Selection = { kind: "pad", n };
              return (
                <button
                  key={idx}
                  type="button"
                  onClick={() => onSelect(sel)}
                  className={cn(
                    "relative size-[60px] overflow-hidden rounded-md border bg-muted/40 text-left transition-colors hover:bg-accent",
                    s.pads_on[idx] && "border-foreground",
                    same(selected, sel) && "ring-2 ring-primary ring-offset-1 ring-offset-card",
                  )}
                >
                  <span className="absolute inset-x-0 bottom-0 bg-foreground/80" style={{ height: `${(v / 4095) * 100}%` }} />
                  <span className="relative flex h-full flex-col justify-between p-1.5 text-white mix-blend-difference">
                    <span className="text-[11px] font-semibold">{n}</span>
                    <span className="font-mono text-[10px] opacity-80">{s.transport?.pad_labels?.[n - 1] ?? noteName(c.pads.notes[n - 1])}</span>
                  </span>
                </button>
              );
            })}
          </div>
        </div>
      </div>
    </div>
  );
}

// ---------------------------------------------------------------------------
// Inspector

function LayerBlock({ title, hint, children }: { title: string; hint?: string; children: ReactNode }) {
  return (
    <div className="rounded-md border p-3">
      <div className="mb-2.5">
        <div className="text-xs font-semibold">{title}</div>
        {hint && <div className="text-[11px] text-muted-foreground">{hint}</div>}
      </div>
      {children}
    </div>
  );
}

function BindingPair({ m, name }: { m: Mikro; name: string }) {
  const c = m.config!;
  const fn = m.controls?.maschine.find(([n]) => n === name)?.[1];
  const set = (layer: Layer, a: Action | undefined) =>
    m.update((d) => {
      if (a) d[layer][name] = a;
      else delete d[layer][name];
    });
  return (
    <>
      <LayerBlock title="Press">
        <ActionEditor action={c.bindings[name]} onChange={(a) => set("bindings", a)} maschine={fn} />
      </LayerBlock>
      <LayerBlock title="SHIFT + press">
        <ActionEditor action={c.bindings_shift[name]} onChange={(a) => set("bindings_shift", a)} maschine={fn} shiftLayer />
      </LayerBlock>
    </>
  );
}

function PadInspector({ m, n }: { m: Mikro; n: number }) {
  const c = m.config!;
  const note = c.pads.notes[n - 1];
  const [base, setBase] = useState(c.pads.notes[0] ?? 36);
  const shiftAll = (d: number) => m.update((x) => void (x.pads.notes = x.pads.notes.map((v) => Math.min(127, Math.max(0, v + d)))));
  return (
    <>
      <LayerBlock title="Note" hint="Velocity comes from how hard you hit. Tune it on the Pad feel page.">
        <div className="flex items-end gap-2">
          <Field label={noteName(note)} className="w-24">
            <NumberInput value={note} min={0} max={127} onChange={(v) => m.update((d) => void (d.pads.notes[n - 1] = v))} />
          </Field>
          <Button variant="outline" size="sm" className="h-8" onClick={() => m.update((d) => void (d.pads.notes[n - 1] = Math.max(0, note - 12)))}>
            −12
          </Button>
          <Button variant="outline" size="sm" className="h-8" onClick={() => m.update((d) => void (d.pads.notes[n - 1] = Math.min(127, note + 12)))}>
            +12
          </Button>
        </div>
      </LayerBlock>
      <LayerBlock title="All pads">
        <div className="grid gap-3">
          <div className="flex items-end gap-2">
            <Field label={`Chromatic from ${noteName(base)}`} className="w-28">
              <NumberInput value={base} min={0} max={112} onChange={setBase} />
            </Field>
            <Button
              variant="outline"
              size="sm"
              className="h-8"
              onClick={() => m.update((d) => void (d.pads.notes = Array.from({ length: 16 }, (_, i) => Math.min(127, base + i))))}
            >
              Fill pads 1–16
            </Button>
          </div>
          <div className="flex gap-2">
            <Button variant="outline" size="sm" className="h-8" onClick={() => shiftAll(-12)}>Octave down</Button>
            <Button variant="outline" size="sm" className="h-8" onClick={() => shiftAll(12)}>Octave up</Button>
          </div>
        </div>
      </LayerBlock>
    </>
  );
}

const STRIP_LABEL: Record<StripFn, string> = { off: "off", pitch: "pitch bend", mod: "mod wheel", perform: "perform", notes: "strum notes" };

function StripInspector({ m }: { m: Mikro }) {
  const c = m.config!;
  const fn = m.session?.strip ?? "pitch";
  return (
    <LayerBlock title="Touch" hint="Chosen live with PITCH, MOD, PERFORM and NOTES above the strip (press the lit one again to turn it off).">
      <div className="grid gap-3">
        <Field label="Strip sends">
          <Select value={fn} onValueChange={(v: StripFn) => m.perform({ cmd: "set_strip", value: v })}>
            <SelectTrigger className="h-8"><SelectValue /></SelectTrigger>
            <SelectContent>
              <SelectItem value="pitch">Pitch bend (springs back)</SelectItem>
              <SelectItem value="mod">Mod wheel (holds)</SelectItem>
              <SelectItem value="perform">Perform CC (holds)</SelectItem>
              <SelectItem value="notes">Strum the pads' notes</SelectItem>
              <SelectItem value="off">Nothing</SelectItem>
            </SelectContent>
          </Select>
        </Field>
        <div className="grid grid-cols-2 gap-3">
          <Field label="MOD sends CC">
            <NumberInput value={c.strip.mod_cc} min={0} max={127} onChange={(v) => m.update((d) => void (d.strip.mod_cc = v))} />
          </Field>
          <Field label="PERFORM sends CC">
            <NumberInput value={c.strip.perform_cc} min={0} max={127} onChange={(v) => m.update((d) => void (d.strip.perform_cc = v))} />
          </Field>
        </div>
      </div>
    </LayerBlock>
  );
}

function EncoderInspector({ m }: { m: Mikro }) {
  const c = m.config!;
  const turn = (layer: Layer, title: string, hint?: string) => (
    <LayerBlock title={title} hint={hint}>
      <div className="grid gap-4">
        {(["encoder_cw", "encoder_ccw"] as const).map((n) => (
          <div key={n}>
            <div className="mb-1.5 text-[11px] font-medium text-muted-foreground">{n === "encoder_cw" ? "Clockwise, per click" : "Anticlockwise, per click"}</div>
            <ActionEditor
              action={c[layer][n]}
              onChange={(a) =>
                m.update((d) => {
                  if (a) d[layer][n] = a;
                  else delete d[layer][n];
                })
              }
            />
          </div>
        ))}
      </div>
    </LayerBlock>
  );
  return (
    <>
      <LayerBlock title="Turn">
        <div className="grid grid-cols-2 gap-3">
          <Field label="Sends">
            <Select value={c.encoder.mode} onValueChange={(v: EncoderMode) => m.update((d) => void (d.encoder.mode = v))}>
              <SelectTrigger className="h-8"><SelectValue /></SelectTrigger>
              <SelectContent>
                <SelectItem value="maschine">The screen (Maschine)</SelectItem>
                <SelectItem value="cc_relative">Relative CC</SelectItem>
                <SelectItem value="bindings">A binding per click</SelectItem>
                <SelectItem value="off">Nothing</SelectItem>
              </SelectContent>
            </Select>
          </Field>
          {c.encoder.mode === "cc_relative" && (
            <Field label="CC number">
              <NumberInput value={c.encoder.cc} min={0} max={127} onChange={(v) => m.update((d) => void (d.encoder.cc = v))} />
            </Field>
          )}
        </div>
        {c.encoder.mode === "maschine" && (
          <p className="mt-2 text-[11px] text-muted-foreground">Edits whatever the Mikro screen shows: root, scale, tempo, step page, control parameters and so on. LEFT/RIGHT change the parameter.</p>
        )}
        {c.encoder.mode === "cc_relative" && (
          <p className="mt-2 text-[11px] text-muted-foreground">Sends 64 + clicks (65 = one step clockwise). Set the DAW control to relative, “binary offset”.</p>
        )}
      </LayerBlock>
      {c.encoder.mode === "bindings" && turn("bindings", "Turn bindings")}
      {turn("bindings_shift", "SHIFT + turn", "Used while SHIFT is held, whatever the mode above.")}
      <div className="text-[11px] font-medium uppercase tracking-wide text-muted-foreground">Push</div>
      <BindingPair m={m} name="encoder_push" />
    </>
  );
}

function Inspector({ m, sel }: { m: Mikro; sel: Selection | null }) {
  if (!sel)
    return (
      <div className="grid h-full min-h-48 place-items-center rounded-lg border border-dashed p-6 text-center text-sm text-muted-foreground">
        <div>
          <MousePointerClick className="mx-auto mb-2 size-5" />
          Press any control on the Mikro, or click it here, to change what it does.
        </div>
      </div>
    );

  const title =
    sel.kind === "button" ? label(sel.name) : sel.kind === "pad" ? `Pad ${sel.n}` : sel.kind === "strip" ? "Touch strip" : "Encoder";
  return (
    <Section title={title} className="grid content-start gap-3">
      <div className="grid gap-3">
        {sel.kind === "button" && sel.name === "shift" && (
          <p className="text-xs text-muted-foreground">
            SHIFT switches every other control to its SHIFT binding while held. It can't be bound itself.
          </p>
        )}
        {sel.kind === "button" && sel.name !== "shift" && <BindingPair m={m} name={sel.name} />}
        {sel.kind === "pad" && <PadInspector m={m} n={sel.n} />}
        {sel.kind === "strip" && <StripInspector m={m} />}
        {sel.kind === "encoder" && <EncoderInspector m={m} />}
      </div>
    </Section>
  );
}

// ---------------------------------------------------------------------------

/** Follow the hardware: whatever was just touched becomes the selection. */
function useHardwareSelect(m: Mikro, enabled: boolean, onSelect: (s: Selection) => void) {
  const prev = useRef(m.snapshot);
  useEffect(() => {
    const p = prev.current;
    const s = m.snapshot;
    prev.current = s;
    if (!enabled || !m.controls) return;
    const names = m.controls.buttons;
    for (let bit = 0; bit < names.length; bit++) {
      const name = names[bit];
      if (!name || name === "shift" || name === "encoder_touch") continue;
      if (bitSet(s.buttons, bit) && !bitSet(p.buttons, bit)) {
        return onSelect(name === "encoder_push" ? { kind: "encoder" } : { kind: "button", name });
      }
    }
    for (let idx = 0; idx < 16; idx++) {
      if (s.pads_on[idx] && !p.pads_on[idx]) return onSelect({ kind: "pad", n: padNumber(idx) });
    }
    if (s.strip > 0 && p.strip === 0) return onSelect({ kind: "strip" });
    if (s.encoder !== p.encoder) return onSelect({ kind: "encoder" });
  }, [m.snapshot, m.controls, enabled, onSelect]);
}

export function MappingPage({ m, selected, onSelect }: { m: Mikro; selected: Selection | null; onSelect: (s: Selection) => void }) {
  const [layer, setLayer] = useState<Layer>("bindings");
  const [follow, setFollow] = useState(true);
  useHardwareSelect(m, follow, onSelect);
  const shown: Layer = m.snapshot.shift ? "bindings_shift" : layer;

  return (
    <>
      <PageHeader
        title="Mapping"
        description="What each control sends. Changes apply as you make them."
        actions={
          <label className="flex items-center gap-2 text-xs text-muted-foreground">
            <Switch checked={follow} onCheckedChange={setFollow} />
            Select by pressing on the Mikro
          </label>
        }
      />
      <div className="grid gap-4 min-[1240px]:grid-cols-[minmax(0,1fr)_340px]">
        <Section
          title="Controls"
          description="Labels show the current binding. Hold SHIFT on the Mikro to see the SHIFT layer."
          action={
            <div className="flex rounded-md border p-0.5">
              {(["bindings", "bindings_shift"] as Layer[]).map((l) => (
                <button
                  key={l}
                  type="button"
                  onClick={() => setLayer(l)}
                  className={cn(
                    "rounded-[5px] px-2.5 py-1 text-xs transition-colors",
                    shown === l ? "bg-foreground text-background" : "text-muted-foreground hover:text-foreground",
                  )}
                >
                  {l === "bindings" ? "Normal" : "SHIFT"}
                </button>
              ))}
            </div>
          }
        >
          <DeviceMap m={m} layer={shown} selected={selected} onSelect={onSelect} />
        </Section>
        <div className="min-[1240px]:sticky min-[1240px]:top-0 min-[1240px]:self-start">
          <Inspector m={m} sel={selected} />
        </div>
      </div>
    </>
  );
}

