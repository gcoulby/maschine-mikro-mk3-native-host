import { useEffect, useState } from "react";
import { Input } from "@/components/ui/input";
import { Select, SelectContent, SelectItem, SelectTrigger, SelectValue } from "@/components/ui/select";
import { NumberInput, Section } from "@/components/fields";
import type { Mikro } from "@/hooks/useMikro";
import { api } from "@/lib/api";
import { BUTTON_GROUPS, label } from "@/lib/format";
import type { Action } from "@/lib/types";
import { cn } from "@/lib/utils";

type Kind = "none" | Action["type"];

const DEFAULTS: Record<Exclude<Kind, "none">, Action> = {
  key: { type: "key", keys: "" },
  cc: { type: "cc", cc: 20, on: 127, off: 0 },
  note: { type: "note", note: 60, velocity: 100 },
};

function KeyInput({ value, onChange }: { value: string; onChange: (v: string) => void }) {
  const [error, setError] = useState<string | null>(null);
  useEffect(() => {
    if (!value.trim()) return setError("enter a key, e.g. Ctrl+S");
    const t = setTimeout(() => {
      api.checkKeys(value).then(() => setError(null), (e) => setError(String(e)));
    }, 200);
    return () => clearTimeout(t);
  }, [value]);
  return (
    <div className="min-w-0 flex-1">
      <Input
        value={value}
        placeholder="Ctrl+Shift+S"
        onChange={(e) => onChange(e.target.value)}
        aria-invalid={!!error}
        title={error ?? undefined}
        className={cn("h-8 font-mono text-xs", error && "border-destructive")}
      />
      {error && <p className="mt-0.5 truncate text-[10px] text-destructive">{error}</p>}
    </div>
  );
}

function ActionEditor({ action, onChange }: { action: Action | undefined; onChange: (a: Action | undefined) => void }) {
  const kind: Kind = action?.type ?? "none";
  return (
    <div className="flex items-start gap-1.5">
      <Select value={kind} onValueChange={(k: Kind) => onChange(k === "none" ? undefined : structuredClone(DEFAULTS[k]))}>
        <SelectTrigger size="sm" className="h-8 w-[92px] shrink-0 text-xs">
          <SelectValue />
        </SelectTrigger>
        <SelectContent>
          <SelectItem value="none">None</SelectItem>
          <SelectItem value="key">Key</SelectItem>
          <SelectItem value="cc">MIDI CC</SelectItem>
          <SelectItem value="note">MIDI note</SelectItem>
        </SelectContent>
      </Select>
      {action?.type === "key" && <KeyInput value={action.keys} onChange={(keys) => onChange({ ...action, keys })} />}
      {action?.type === "cc" && (
        <div className="grid flex-1 grid-cols-3 gap-1.5">
          <NumberInput aria-label="CC number" value={action.cc} min={0} max={127} onChange={(cc) => onChange({ ...action, cc })} />
          <NumberInput aria-label="Value on press" value={action.on} min={0} max={127} onChange={(on) => onChange({ ...action, on })} />
          <Input
            aria-label="Value on release (blank = none)"
            placeholder="—"
            className="h-8 tabular-nums"
            value={action.off ?? ""}
            onChange={(e) => {
              const v = parseInt(e.target.value, 10);
              onChange({ ...action, off: Number.isNaN(v) ? null : Math.min(127, Math.max(0, v)) });
            }}
          />
        </div>
      )}
      {action?.type === "note" && (
        <div className="grid flex-1 grid-cols-2 gap-1.5">
          <NumberInput aria-label="Note" value={action.note} min={0} max={127} onChange={(note) => onChange({ ...action, note })} />
          <NumberInput aria-label="Velocity" value={action.velocity} min={1} max={127} onChange={(velocity) => onChange({ ...action, velocity })} />
        </div>
      )}
    </div>
  );
}

export function ControlsPanel({ m }: { m: Mikro }) {
  const c = m.draft!;
  const groups = [
    ...BUTTON_GROUPS.map((g) => ({ ...g, items: g.items.filter((n) => n !== "shift" && n !== "encoder_touch") })),
    { title: "Encoder turn", items: ["encoder_cw", "encoder_ccw"] },
  ].filter((g) => g.items.length);

  const set = (layer: "bindings" | "bindings_shift", name: string, a: Action | undefined) =>
    m.update((d) => {
      if (a) d[layer][name] = a;
      else delete d[layer][name];
    });

  return (
    <Section
      title="Button bindings"
      description={
        <>
          Each button can send a key combo (held while the button is held), a MIDI CC or a MIDI note.
          The SHIFT column applies while SHIFT is held. CC fields are <span className="font-medium">number · press value · release value</span> (blank = send nothing on release).
          Encoder turn bindings are used when the encoder mode is "Bindings", and in the SHIFT layer always.
        </>
      }
    >
      <div className="overflow-hidden rounded-md border">
        <div className="grid grid-cols-[150px_1fr_1fr] gap-3 border-b bg-muted/50 px-3 py-2 text-[11px] font-medium uppercase tracking-wide text-muted-foreground">
          <span>Control</span>
          <span>Normal</span>
          <span>With SHIFT</span>
        </div>
        {groups.map((g) => (
          <div key={g.title}>
            <div className="border-b bg-muted/20 px-3 py-1 text-[11px] font-medium text-muted-foreground">{g.title}</div>
            {g.items.map((name) => (
              <div key={name} className="grid grid-cols-[150px_1fr_1fr] items-start gap-3 border-b px-3 py-1.5 last:border-b-0">
                <span className="pt-1.5 text-sm">{label(name)}</span>
                <ActionEditor action={c.bindings[name]} onChange={(a) => set("bindings", name, a)} />
                <ActionEditor action={c.bindings_shift[name]} onChange={(a) => set("bindings_shift", name, a)} />
              </div>
            ))}
          </div>
        ))}
      </div>
    </Section>
  );
}
