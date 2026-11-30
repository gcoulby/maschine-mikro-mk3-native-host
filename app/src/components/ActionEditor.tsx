import { useEffect, useState } from "react";
import { Circle, Keyboard, Music, SlidersHorizontal, Sparkles, X } from "lucide-react";
import { Button } from "@/components/ui/button";
import { Input } from "@/components/ui/input";
import { Field, NumberInput } from "@/components/fields";
import { api } from "@/lib/api";
import { comboFromEvent, noteName } from "@/lib/format";
import type { Action } from "@/lib/types";
import { cn } from "@/lib/utils";

type Kind = Action["type"];

const DEFAULTS: Record<Kind, Action> = {
  key: { type: "key", keys: "" },
  cc: { type: "cc", cc: 20, on: 127, off: 0 },
  note: { type: "note", note: 60, velocity: 100 },
  maschine: { type: "maschine" },
};

const KINDS: { kind: Kind; label: string; icon: typeof Keyboard }[] = [
  { kind: "key", label: "Key", icon: Keyboard },
  { kind: "cc", label: "MIDI CC", icon: SlidersHorizontal },
  { kind: "note", label: "MIDI note", icon: Music },
];

/** Click, then press the combo. The text can still be edited by hand. */
function KeyRecorder({ value, onChange }: { value: string; onChange: (v: string) => void }) {
  const [recording, setRecording] = useState(false);
  const [error, setError] = useState<string | null>(null);

  useEffect(() => {
    if (!value.trim()) return setError(null);
    const t = setTimeout(() => api.checkKeys(value).then(() => setError(null), (e) => setError(String(e))), 200);
    return () => clearTimeout(t);
  }, [value]);

  return (
    <Field
      label="Key combo"
      hint={
        error ? (
          <span className="text-destructive">{error}</span>
        ) : recording ? (
          "Press the combo now. Esc cancels."
        ) : (
          "Held for as long as the button is held. Click Record and press the keys, or type e.g. Ctrl+Shift+S."
        )
      }
    >
      <div className="flex gap-2">
        <Input
          value={recording ? "" : value}
          placeholder={recording ? "Waiting for keys…" : "Ctrl+Shift+S"}
          onChange={(e) => onChange(e.target.value)}
          onKeyDown={(e) => {
            if (!recording) return;
            e.preventDefault();
            if (e.code === "Escape" && !e.ctrlKey && !e.shiftKey && !e.altKey) return setRecording(false);
            const combo = comboFromEvent(e);
            if (combo) {
              onChange(combo);
              setRecording(false);
            }
          }}
          onBlur={() => setRecording(false)}
          aria-invalid={!!error}
          className={cn("h-8 font-mono text-xs", recording && "border-foreground ring-1 ring-foreground/30")}
        />
        <Button
          variant={recording ? "default" : "outline"}
          size="sm"
          className="h-8 shrink-0"
          onMouseDown={(e) => e.preventDefault()}
          onClick={(e) => {
            setRecording((r) => !r);
            (e.currentTarget.previousSibling as HTMLInputElement | null)?.focus();
          }}
        >
          <Circle className={cn("size-3", recording && "fill-current")} /> Record
        </Button>
      </div>
    </Field>
  );
}

/** Edit one binding: none / key / CC / note. */
/**
 * Edit one binding: none / Maschine function / key / CC / note.
 * `maschine` is the control's built-in function, if it has one.
 */
export function ActionEditor({ action, onChange, maschine, shiftLayer }: {
  action: Action | undefined;
  onChange: (a: Action | undefined) => void;
  maschine?: string;
  shiftLayer?: boolean;
}) {
  const kinds = maschine ? [{ kind: "maschine" as Kind, label: "Maschine", icon: Sparkles }, ...KINDS] : KINDS;
  return (
    <div className="grid gap-3">
      <div className="flex flex-wrap gap-1.5">
        {kinds.map(({ kind, label, icon: Icon }) => (
          <Button
            key={kind}
            variant={action?.type === kind ? "default" : "outline"}
            size="sm"
            className="h-7 px-2.5 text-xs"
            onClick={() => action?.type !== kind && onChange(structuredClone(DEFAULTS[kind]))}
          >
            <Icon className="size-3.5" /> {label}
          </Button>
        ))}
        {action && (
          <Button variant="ghost" size="sm" className="h-7 px-2 text-xs text-muted-foreground" onClick={() => onChange(undefined)}>
            <X className="size-3.5" /> Clear
          </Button>
        )}
      </div>

      {!action && (
        <p className="text-xs text-muted-foreground">
          {shiftLayer && maschine ? "Uses the SHIFT variant of the Maschine function, if it has one." : "Does nothing."}
        </p>
      )}
      {action?.type === "maschine" && <p className="text-xs leading-relaxed text-muted-foreground">{maschine ?? "This control has no Maschine function."}</p>}

      {action?.type === "key" && <KeyRecorder value={action.keys} onChange={(keys) => onChange({ ...action, keys })} />}

      {action?.type === "cc" && (
        <div className="grid grid-cols-3 gap-3">
          <Field label="CC number">
            <NumberInput value={action.cc} min={0} max={127} onChange={(cc) => onChange({ ...action, cc })} />
          </Field>
          <Field label="On press">
            <NumberInput value={action.on} min={0} max={127} onChange={(on) => onChange({ ...action, on })} />
          </Field>
          <Field label="On release">
            <Input
              placeholder="nothing"
              className="h-8 tabular-nums"
              value={action.off ?? ""}
              onChange={(e) => {
                const v = parseInt(e.target.value, 10);
                onChange({ ...action, off: Number.isNaN(v) ? null : Math.min(127, Math.max(0, v)) });
              }}
            />
          </Field>
        </div>
      )}

      {action?.type === "note" && (
        <div className="grid grid-cols-2 gap-3">
          <Field label={`Note · ${noteName(action.note)}`}>
            <NumberInput value={action.note} min={0} max={127} onChange={(note) => onChange({ ...action, note })} />
          </Field>
          <Field label="Velocity">
            <NumberInput value={action.velocity} min={1} max={127} onChange={(velocity) => onChange({ ...action, velocity })} />
          </Field>
        </div>
      )}
    </div>
  );
}
