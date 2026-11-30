import { useEffect, useRef } from "react";
import { Circle, Eraser, Metronome, Play, Redo2, RotateCcw, Square, Undo2 } from "lucide-react";
import { Button } from "@/components/ui/button";
import { Input } from "@/components/ui/input";
import { Select, SelectContent, SelectItem, SelectTrigger, SelectValue } from "@/components/ui/select";
import { Slider } from "@/components/ui/slider";
import { Switch } from "@/components/ui/switch";
import { Field, NumberInput, PageHeader, Section } from "@/components/fields";
import type { Mikro } from "@/hooks/useMikro";
import { noteName } from "@/lib/format";
import type { ArpType, ChordMode, PadMode, PerformView, Session } from "@/lib/types";
import { cn } from "@/lib/utils";

const PPQN = 96;
const BAR = PPQN * 4;
const GRID_TICKS = [48, 24, 12, 32, 16];
const GROUPS = "ABCDEFGH";

const MODES: { id: PadMode; label: string; hint: string }[] = [
  { id: "pad", label: "Pads", hint: "Each pad plays one sound" },
  { id: "keyboard", label: "Keyboard", hint: "The selected sound across the pads in a scale" },
  { id: "chords", label: "Chords", hint: "Each pad plays a chord" },
  { id: "step", label: "Step", hint: "Pads are 16 steps of the selected sound" },
];

const ARPS: { id: ArpType; label: string }[] = [
  { id: "up", label: "Up" },
  { id: "down", label: "Down" },
  { id: "up_down", label: "Up-down" },
  { id: "played", label: "As played" },
  { id: "chord", label: "Chord" },
  { id: "random", label: "Random" },
];

/** The Mikro's 128x32 screen, drawn from the page-format bytes. */
function Screen({ bytes }: { bytes: number[] | undefined }) {
  const ref = useRef<HTMLCanvasElement>(null);
  useEffect(() => {
    const c = ref.current;
    if (!c) return;
    const ctx = c.getContext("2d")!;
    const img = ctx.createImageData(128, 32);
    for (let y = 0; y < 32; y++) {
      for (let x = 0; x < 128; x++) {
        const on = bytes ? (bytes[(y >> 3) * 128 + x] >> (y & 7)) & 1 : 0;
        const i = (y * 128 + x) * 4;
        const v = on ? 235 : 22;
        img.data[i] = v;
        img.data[i + 1] = v;
        img.data[i + 2] = v;
        img.data[i + 3] = 255;
      }
    }
    ctx.putImageData(img, 0, 0);
  }, [bytes]);
  return (
    <canvas
      ref={ref}
      width={128}
      height={32}
      className="w-full rounded-md border border-neutral-800 bg-neutral-950"
      style={{ imageRendering: "pixelated", aspectRatio: "4 / 1" }}
      aria-label="Mikro screen"
    />
  );
}

function Transport({ m, s, t }: { m: Mikro; s: Session; t: PerformView | null }) {
  const pos = t?.position;
  const len = s.groups[s.group].patterns[s.groups[s.group].pattern].length;
  const bar = pos != null ? Math.floor(pos / BAR) + 1 : 1;
  const beat = pos != null ? Math.floor((pos % BAR) / PPQN) + 1 : 1;
  return (
    <div className="flex flex-wrap items-center gap-2">
      <Button size="icon" variant={t?.playing ? "default" : "outline"} className="size-9" onClick={() => m.perform({ cmd: "play" })} title="Play / pause">
        <Play className="size-4" />
      </Button>
      <Button size="icon" variant="outline" className="size-9" onClick={() => m.perform({ cmd: "stop" })} title="Stop">
        <Square className="size-4" />
      </Button>
      <Button
        size="icon"
        variant="outline"
        className={cn("size-9", (t?.recording || t?.count_in) && "border-red-500 bg-red-500/15 text-red-600 dark:text-red-400")}
        onClick={() => m.perform({ cmd: "record" })}
        title="Record"
      >
        <Circle className={cn("size-4", t?.recording && "fill-current")} />
      </Button>
      <Button size="icon" variant="outline" className="size-9" onClick={() => m.perform({ cmd: "restart" })} title="Restart">
        <RotateCcw className="size-4" />
      </Button>
      <div className="ml-2 rounded-md border px-3 py-1.5 font-mono text-sm tabular-nums">
        {bar}.{beat} <span className="text-muted-foreground">/ {len / BAR} bar{len / BAR === 1 ? "" : "s"}</span>
      </div>
      <div className="ml-auto flex items-center gap-2">
        <span className="text-xs text-muted-foreground">BPM</span>
        <Input
          type="number"
          step={0.1}
          className="h-9 w-20 tabular-nums"
          value={s.bpm.toFixed(1)}
          onChange={(e) => {
            const v = parseFloat(e.target.value);
            if (!Number.isNaN(v)) m.perform({ cmd: "set_bpm", value: v });
          }}
        />
        <span className="ml-2 text-xs text-muted-foreground">Swing</span>
        <div className="w-28">
          <Slider min={0} max={100} value={[s.swing]} onValueChange={([v]) => m.perform({ cmd: "set_swing", value: v })} />
        </div>
        <span className="w-9 text-xs tabular-nums">{s.swing}%</span>
        <Button
          size="icon"
          variant={s.metronome ? "default" : "outline"}
          className="size-9"
          onClick={() => m.perform({ cmd: "set_metronome", value: !s.metronome })}
          title="Metronome (notes on the metronome channel)"
        >
          <Metronome className="size-4" />
        </Button>
      </div>
    </div>
  );
}

function ModeSettings({ m, s }: { m: Mikro; s: Session }) {
  const mu = m.music;
  const notes = Array.from({ length: 116 }, (_, i) => i);
  const chordTypes = s.scale === 0 ? mu?.chords_chromatic : mu?.chords_scale;
  return (
    <Section title="Pad mode" description={MODES.find((x) => x.id === s.mode)?.hint}>
      <div className="mb-4 grid grid-cols-4 gap-1 rounded-md border p-1">
        {MODES.map((x) => (
          <button
            key={x.id}
            type="button"
            onClick={() => m.perform({ cmd: "set_mode", value: x.id })}
            className={cn("rounded-[5px] py-1.5 text-xs transition-colors", s.mode === x.id ? "bg-foreground text-background" : "text-muted-foreground hover:text-foreground")}
          >
            {x.label}
          </button>
        ))}
      </div>
      <div className="grid grid-cols-2 gap-3">
        {(s.mode === "keyboard" || s.mode === "chords") && (
          <>
            <Field label="Root note (pad 1)">
              <Select value={String(s.root)} onValueChange={(v) => m.perform({ cmd: "set_root", value: Number(v) })}>
                <SelectTrigger className="h-8"><SelectValue /></SelectTrigger>
                <SelectContent className="max-h-72">
                  {notes.map((n) => (
                    <SelectItem key={n} value={String(n)}>{noteName(n)}</SelectItem>
                  ))}
                </SelectContent>
              </Select>
            </Field>
            {!(s.mode === "chords" && s.chord_mode === "chord_set") && (
              <Field label="Scale">
                <Select value={String(s.scale)} onValueChange={(v) => m.perform({ cmd: "set_scale", value: Number(v) })}>
                  <SelectTrigger className="h-8"><SelectValue /></SelectTrigger>
                  <SelectContent className="max-h-72">
                    {mu?.scales.map((n, i) => (
                      <SelectItem key={n} value={String(i)}>{n}</SelectItem>
                    ))}
                  </SelectContent>
                </Select>
              </Field>
            )}
          </>
        )}
        {s.mode === "chords" && (
          <>
            <Field label="Chord mode">
              <Select value={s.chord_mode} onValueChange={(v: ChordMode) => m.perform({ cmd: "set_chord_mode", value: v })}>
                <SelectTrigger className="h-8"><SelectValue /></SelectTrigger>
                <SelectContent>
                  <SelectItem value="harmonizer">Harmonizer (in the scale)</SelectItem>
                  <SelectItem value="chord_set">Chord set (pads 1–12)</SelectItem>
                </SelectContent>
              </Select>
            </Field>
            {s.chord_mode === "harmonizer" ? (
              <Field label="Chord type">
                <Select value={String(s.chord_type)} onValueChange={(v) => m.perform({ cmd: "set_chord_type", value: Number(v) })}>
                  <SelectTrigger className="h-8"><SelectValue /></SelectTrigger>
                  <SelectContent>
                    {chordTypes?.map((n, i) => (
                      <SelectItem key={n} value={String(i)}>{n}</SelectItem>
                    ))}
                  </SelectContent>
                </Select>
              </Field>
            ) : (
              <Field label="Chord set">
                <Select value={String(s.chord_set)} onValueChange={(v) => m.perform({ cmd: "set_chord_set", value: Number(v) })}>
                  <SelectTrigger className="h-8"><SelectValue /></SelectTrigger>
                  <SelectContent>
                    {mu?.chord_sets.map((n, i) => (
                      <SelectItem key={n} value={String(i)}>{n}</SelectItem>
                    ))}
                  </SelectContent>
                </Select>
              </Field>
            )}
            <Field label="Position">
              <Select
                value={s.chord_auto ? "auto" : String(s.chord_position)}
                onValueChange={(v) => {
                  if (v === "auto") m.perform({ cmd: "set_chord_auto", value: true });
                  else {
                    m.perform({ cmd: "set_chord_auto", value: false });
                    m.perform({ cmd: "set_position", value: Number(v) });
                  }
                }}
              >
                <SelectTrigger className="h-8"><SelectValue /></SelectTrigger>
                <SelectContent>
                  <SelectItem value="auto">Auto (smooth voice leading)</SelectItem>
                  {[-4, -3, -2, -1, 0, 1, 2, 3, 4].map((p) => (
                    <SelectItem key={p} value={String(p)}>{p === 0 ? "Root position" : p > 0 ? `+${p}` : p}</SelectItem>
                  ))}
                </SelectContent>
              </Select>
            </Field>
          </>
        )}
        {(s.mode === "pad" || s.mode === "step") && (
          <Field label="Transpose (semitones)" hint="SHIFT + pads 13–16 on the Mikro.">
            <NumberInput value={s.pad_transpose} min={-48} max={48} onChange={(v) => m.perform({ cmd: "set_transpose", value: v })} />
          </Field>
        )}
        <Field label="Note repeat / arp rate" hint="Hold NOTE REPEAT and play pads. SHIFT + NOTE REPEAT latches.">
          <Select value={String(s.repeat_rate)} onValueChange={(v) => m.perform({ cmd: "set_repeat_rate", value: Number(v) })}>
            <SelectTrigger className="h-8"><SelectValue /></SelectTrigger>
            <SelectContent>
              {mu?.rates.map((n, i) => (
                <SelectItem key={n} value={String(i)}>{n}</SelectItem>
              ))}
            </SelectContent>
          </Select>
        </Field>
        {(s.mode === "keyboard" || s.mode === "chords") && (
          <Field label="Arp type">
            <Select value={s.arp_type} onValueChange={(v: ArpType) => m.perform({ cmd: "set_arp_type", value: v })}>
              <SelectTrigger className="h-8"><SelectValue /></SelectTrigger>
              <SelectContent>
                {ARPS.map((a) => (
                  <SelectItem key={a.id} value={a.id}>{a.label}</SelectItem>
                ))}
              </SelectContent>
            </Select>
          </Field>
        )}
      </div>
      <div className="mt-4 flex items-center justify-between rounded-md border p-3">
        <div>
          <div className="text-sm font-medium">Fixed velocity</div>
          <div className="text-xs text-muted-foreground">FIXED VEL on the Mikro. SHIFT + FIXED VEL: 16 velocities.</div>
        </div>
        <div className="flex items-center gap-3">
          <NumberInput className="w-16" value={s.fixed_velocity} min={1} max={127} onChange={(v) => m.perform({ cmd: "set_fixed_velocity", value: v })} />
          <Switch checked={s.fixed_vel} onCheckedChange={(v) => m.perform({ cmd: "set_fixed_vel", value: v })} />
        </div>
      </div>
    </Section>
  );
}

function Groups({ m, s }: { m: Mikro; s: Session }) {
  const routing = m.config?.midi.routing ?? "split";
  const g = s.groups[s.group];
  return (
    <Section title="Groups" description="Hold GROUP and press pads 9–16 on the Mikro. All groups play together.">
      <div className="grid grid-cols-8 gap-1.5">
        {s.groups.map((grp, i) => {
          const content = grp.patterns.some((p) => p.events.length || p.auto?.length);
          return (
            <div key={i} className="grid gap-1">
              <button
                type="button"
                onClick={() => m.perform({ cmd: "select_group", value: i })}
                className={cn(
                  "h-9 rounded-md border text-sm font-semibold transition-colors",
                  i === s.group ? "border-foreground bg-foreground text-background" : content ? "bg-accent" : "hover:bg-accent",
                  grp.muted && "opacity-40",
                )}
              >
                {GROUPS[i]}
              </button>
              <div className="flex gap-0.5">
                <button
                  type="button"
                  onClick={() => m.perform({ cmd: "toggle_group_mute", value: i })}
                  className={cn("flex-1 rounded border text-[9px] font-semibold", grp.muted ? "bg-amber-500/20 text-amber-700 dark:text-amber-400" : "text-muted-foreground")}
                  title="Mute"
                >
                  M
                </button>
                <button
                  type="button"
                  onClick={() => m.perform({ cmd: "toggle_group_solo", value: i })}
                  className={cn("flex-1 rounded border text-[9px] font-semibold", grp.soloed ? "bg-emerald-500/20 text-emerald-700 dark:text-emerald-400" : "text-muted-foreground")}
                  title="Solo"
                >
                  S
                </button>
              </div>
            </div>
          );
        })}
      </div>
      {routing !== "per_sound" && (
        <div className="mt-4 grid grid-cols-2 gap-3">
          <Field label={`Group ${GROUPS[s.group]} channel`} hint={routing === "split" ? "Pad and step notes." : "Everything this group plays."}>
            <NumberInput value={g.channel} min={1} max={16} onChange={(v) => m.perform({ cmd: "set_group_channels", value: { group: s.group, channel: v, keys_channel: g.keys_channel } })} />
          </Field>
          {routing === "split" && (
            <Field label="Keys channel" hint="Keyboard and chords notes.">
              <NumberInput value={g.keys_channel} min={1} max={16} onChange={(v) => m.perform({ cmd: "set_group_channels", value: { group: s.group, channel: g.channel, keys_channel: v } })} />
            </Field>
          )}
        </div>
      )}
      {routing === "per_sound" && <p className="mt-3 text-xs text-muted-foreground">Routing is “one channel per sound”: pad N plays on channel N in every group. Change it on the MIDI page.</p>}
    </Section>
  );
}

function StepGrid({ m, s, t }: { m: Mikro; s: Session; t: PerformView | null }) {
  const g = s.groups[s.group];
  const pat = g.patterns[g.pattern];
  const grid = GRID_TICKS[s.step_grid] ?? 24;
  const steps = Math.ceil(pat.length / grid);
  const cells = Array.from({ length: 16 }, () => new Map<number, number>());
  for (const e of pat.events) {
    const k = Math.floor(e.tick / grid);
    const row = cells[e.sound];
    row.set(k, Math.max(row.get(k) ?? 0, e.vel));
  }
  const notes = m.config?.pads.notes ?? [];
  const play = t?.position != null ? Math.floor(t.position / grid) : null;
  return (
    <Section
      title={`Pattern ${g.pattern + 1} · group ${GROUPS[s.group]}`}
      description={
        s.step_edit
          ? "Click to toggle steps. On the Mikro: tap a step, then turn the encoder to set its note; LEFT/RIGHT for velocity, position, length."
          : "Click to toggle steps. On the Mikro, tapping a pad adds or removes a step. Turn on Note edit to set each step's note with the encoder."
      }
      action={
        <div className="flex items-center gap-1.5">
          <Select value={String(pat.length / BAR)} onValueChange={(v) => m.perform({ cmd: "set_length", value: Number(v) })}>
            <SelectTrigger size="sm" className="h-8 w-24 text-xs"><SelectValue /></SelectTrigger>
            <SelectContent>
              {[1, 2, 3, 4, 5, 6, 7, 8].map((b) => (
                <SelectItem key={b} value={String(b)}>{b} bar{b > 1 ? "s" : ""}</SelectItem>
              ))}
            </SelectContent>
          </Select>
          <Select value={String(s.step_grid)} onValueChange={(v) => m.perform({ cmd: "set_grid", value: Number(v) })}>
            <SelectTrigger size="sm" className="h-8 w-20 text-xs"><SelectValue /></SelectTrigger>
            <SelectContent>
              {m.music?.grids.map((n, i) => (
                <SelectItem key={n} value={String(i)}>{n}</SelectItem>
              ))}
            </SelectContent>
          </Select>
          <Button
            size="sm"
            variant={s.step_edit ? "default" : "outline"}
            className="h-8 text-xs"
            title="On: a new step is selected and the encoder edits its note. Off: tapping only adds/removes steps."
            onClick={() => m.perform({ cmd: "set_step_edit", value: !s.step_edit })}
          >
            Note edit {s.step_edit ? "on" : "off"}
          </Button>
          <Button size="icon" variant="outline" className="size-8" title="Undo (SHIFT + pad 1)" onClick={() => m.perform({ cmd: "undo" })}><Undo2 className="size-3.5" /></Button>
          <Button size="icon" variant="outline" className="size-8" title="Redo (SHIFT + pad 2)" onClick={() => m.perform({ cmd: "redo" })}><Redo2 className="size-3.5" /></Button>
          <Button size="icon" variant="outline" className="size-8" title="Clear pattern" onClick={() => m.perform({ cmd: "clear_pattern" })}><Eraser className="size-3.5" /></Button>
        </div>
      }
    >
      <div className="mb-3 flex flex-wrap gap-1">
        {g.patterns.map((p, i) => (
          <button
            key={i}
            type="button"
            onClick={() => m.perform({ cmd: "select_pattern", value: i })}
            className={cn(
              "h-7 w-8 rounded border text-[11px] tabular-nums transition-colors",
              i === g.pattern ? "border-foreground bg-foreground text-background" : p.events.length ? "bg-accent" : "text-muted-foreground hover:bg-accent",
            )}
          >
            {i + 1}
          </button>
        ))}
      </div>
      <div className="overflow-x-auto rounded-md border">
        <div className="min-w-max p-1.5">
          {Array.from({ length: 16 }, (_, k) => 15 - k).map((sound) => {
            const pitched = pat.events.some((e) => e.sound === sound && e.keys);
            return (
              <div key={sound} className="flex items-center gap-1 py-px">
                <button
                  type="button"
                  onClick={() => m.perform({ cmd: "select_sound", value: sound })}
                  className={cn(
                    "flex h-5 w-20 shrink-0 items-center justify-between rounded px-1.5 text-[10px] tabular-nums",
                    g.selected_sound === sound ? "bg-foreground text-background" : "text-muted-foreground hover:bg-accent",
                    g.mutes[sound] && "line-through opacity-50",
                  )}
                >
                  <span>Pad {sound + 1}</span>
                  <span className="font-mono opacity-70">{noteName(Math.max(0, Math.min(127, (notes[sound] ?? 0) + s.pad_transpose)))}</span>
                </button>
                <div className="flex gap-px">
                  {Array.from({ length: steps }, (_, step) => {
                    const v = cells[sound].get(step);
                    return (
                      <button
                        key={step}
                        type="button"
                        onClick={() => m.perform({ cmd: "toggle_step", value: { sound, step } })}
                        className={cn(
                          "h-5 w-4 rounded-[3px] border transition-colors",
                          step % 4 === 0 ? "border-border" : "border-transparent",
                          v != null ? (pitched ? "bg-sky-500" : "bg-foreground") : step % 16 < 4 || (step % 16 >= 8 && step % 16 < 12) ? "bg-muted" : "bg-muted/50",
                          play === step && "ring-1 ring-amber-500",
                        )}
                        style={v != null ? { opacity: 0.35 + (v / 127) * 0.65 } : undefined}
                        title={`Step ${step + 1}${v != null ? `, velocity ${v}` : ""}`}
                      />
                    );
                  })}
                </div>
              </div>
            );
          })}
        </div>
      </div>
    </Section>
  );
}

function Scenes({ m, s }: { m: Mikro; s: Session }) {
  return (
    <Section title="Scenes" description="Which pattern each group plays. Click an empty slot to store the current one; right-click to delete.">
      <div className="grid grid-cols-8 gap-1">
        {s.scenes.map((sc, i) => (
          <button
            key={i}
            type="button"
            onClick={() => m.perform({ cmd: "select_scene", value: i })}
            onContextMenu={(e) => {
              e.preventDefault();
              m.perform({ cmd: "clear_scene", value: i });
            }}
            title={sc ? sc.map((p, g) => `${GROUPS[g]}${p + 1}`).join(" ") : "Empty: click to store"}
            className={cn(
              "h-8 rounded border text-[11px] tabular-nums transition-colors",
              s.scene === i ? "border-foreground bg-foreground text-background" : sc ? "bg-accent" : "border-dashed text-muted-foreground hover:bg-accent",
            )}
          >
            {i + 1}
          </button>
        ))}
      </div>
    </Section>
  );
}

function ControlMode({ m, s }: { m: Mikro; s: Session }) {
  const ccs = [m.config?.control.ccs ?? [], m.config?.control.macro_ccs ?? []];
  return (
    <Section title="Control mode" description="PLUG-IN on the Mikro: the encoder sends these. SHIFT + PLUG-IN for macros. Hold AUTO while playing to record movements.">
      {[0, 1].map((bank) => (
        <div key={bank} className="mb-3 last:mb-0">
          <div className="mb-1.5 text-[11px] font-medium uppercase tracking-wide text-muted-foreground">{bank === 0 ? "Parameters" : "Macros"}</div>
          <div className="grid grid-cols-8 gap-2">
            {s.controls[bank].map((v, i) => (
              <div key={i} className="grid justify-items-center gap-1">
                <div className="relative h-20 w-full overflow-hidden rounded border bg-muted/40">
                  <div className="absolute inset-x-0 bottom-0 bg-foreground/70" style={{ height: `${(v / 127) * 100}%` }} />
                  <input
                    type="range"
                    min={0}
                    max={127}
                    value={v}
                    onChange={(e) => m.perform({ cmd: "set_control", value: { bank, index: i, value: Number(e.target.value) } })}
                    className="absolute inset-0 cursor-ns-resize opacity-0"
                    style={{ writingMode: "vertical-lr", direction: "rtl" }}
                    aria-label={`${bank === 0 ? "Parameter" : "Macro"} ${i + 1}`}
                  />
                </div>
                <span className="text-[10px] tabular-nums">{v}</span>
                <span className="text-[9px] text-muted-foreground">CC {ccs[bank][i]}</span>
              </div>
            ))}
          </div>
        </div>
      ))}
    </Section>
  );
}

function Variation({ m, s }: { m: Mikro; s: Session }) {
  return (
    <Section title="Variation" description="VARIATION on the Mikro, then tap a pad. LEFT/RIGHT picks Humanize or Random.">
      <div className="grid gap-4">
        <Field label={`Humanize ${s.humanize}%`} hint="Nudges timing and velocity of that sound's notes.">
          <Slider min={0} max={100} value={[s.humanize]} onValueChange={([v]) => m.perform({ cmd: "set_humanize", value: v })} />
        </Field>
        <Field label={`Random ${s.random}%`} hint="Replaces that sound's notes with random hits at this density.">
          <Slider min={0} max={100} value={[s.random]} onValueChange={([v]) => m.perform({ cmd: "set_random", value: v })} />
        </Field>
      </div>
    </Section>
  );
}

export function PerformPage({ m }: { m: Mikro }) {
  const s = m.session;
  const t = m.snapshot.transport;
  if (!s) return <div className="grid h-64 place-items-center text-sm text-muted-foreground">Loading…</div>;
  return (
    <>
      <PageHeader title="Perform" description="The Maschine side: pad modes, groups, patterns and the sequencer. Everything here is also on the hardware." />
      <div className="grid gap-4">
        <Section title="Transport">
          <Transport m={m} s={s} t={t} />
        </Section>
        <div className="grid gap-4 xl:grid-cols-[minmax(0,1fr)_380px]">
          <StepGrid m={m} s={s} t={t} />
          <div className="grid content-start gap-4">
            <Section title="Screen" description="What the Mikro shows right now.">
              <Screen bytes={t?.screen} />
              {t?.midi_mode && <p className="mt-2 text-xs text-amber-600 dark:text-amber-400">MIDI mode is on (SHIFT + MASCHINE to leave).</p>}
            </Section>
            <ModeSettings m={m} s={s} />
          </div>
        </div>
        <div className="grid gap-4 xl:grid-cols-2">
          <Groups m={m} s={s} />
          <Scenes m={m} s={s} />
          <ControlMode m={m} s={s} />
          <Variation m={m} s={s} />
        </div>
      </div>
    </>
  );
}
