import type { ReactNode } from "react";
import { ArrowRight, Check, CircleDashed, Music, Trash2, TriangleAlert } from "lucide-react";
import { Button } from "@/components/ui/button";
import { ScrollArea } from "@/components/ui/scroll-area";
import { PageHeader, Section } from "@/components/fields";
import type { Mikro } from "@/hooks/useMikro";
import { api } from "@/lib/api";
import { noteName, padNumber } from "@/lib/format";
import type { Page } from "@/App";
import { cn } from "@/lib/utils";

type StepState = "done" | "todo" | "warn";

function Step({ n, state, title, children, action }: { n: number; state: StepState; title: string; children: ReactNode; action?: ReactNode }) {
  return (
    <li className="flex items-start gap-3 py-3 first:pt-0 last:pb-0">
      <span
        className={cn(
          "mt-0.5 grid size-6 shrink-0 place-items-center rounded-full border text-[11px] font-semibold",
          state === "done" && "border-emerald-500/50 bg-emerald-500/10 text-emerald-600 dark:text-emerald-400",
          state === "warn" && "border-amber-500/50 bg-amber-500/10 text-amber-600 dark:text-amber-400",
          state === "todo" && "text-muted-foreground",
        )}
      >
        {state === "done" ? <Check className="size-3.5" /> : state === "warn" ? <TriangleAlert className="size-3.5" /> : n}
      </span>
      <div className="min-w-0 flex-1">
        <div className="text-sm font-medium">{title}</div>
        <div className="text-xs text-muted-foreground">{children}</div>
      </div>
      {action}
    </li>
  );
}

function Setup({ m, go }: { m: Mikro; go: (p: Page) => void }) {
  const s = m.status;
  const dev = s?.device;
  const devState: StepState = dev?.state === "connected" ? "done" : dev?.state === "busy" ? "warn" : "todo";
  const niState: StepState = s?.ni_apps.length ? "warn" : "done";
  const lastTest = m.log.find((e) => e.text.startsWith("test note"));
  const midiState: StepState = s?.midi_port ? "done" : m.config?.midi.port ? "warn" : "todo";
  return (
    <Section title="Setup">
      <ol className="divide-y">
        <Step n={1} state={devState} title="Connect the Mikro MK3">
          {dev?.state === "connected"
            ? `Connected${dev.serial ? `, serial ${dev.serial}` : ""}.`
            : dev?.state === "busy"
              ? `Found but couldn't be opened: ${dev.error}`
              : "Plug it in over USB. It's picked up automatically."}
        </Step>
        <Step n={2} state={niState} title="Close Native Instruments software">
          {s?.ni_apps.length
            ? `${s.ni_apps.join(", ")} is running and will fight this app over the lights and screen.`
            : "Nothing conflicting is running. The NI background service can stay."}
        </Step>
        <Step
          n={3}
          state={midiState}
          title="Choose a MIDI output"
          action={
            midiState !== "done" && (
              <Button size="sm" variant="outline" onClick={() => go("midi")}>
                Set up <ArrowRight className="size-3.5" />
              </Button>
            )
          }
        >
          {s?.midi_port
            ? `Sending to ${s.midi_port}. Select it as a MIDI input in your DAW.`
            : m.config?.midi.port
              ? `Not connected: ${s?.midi_error ?? "port not found"}.`
              : "Pads, strip and encoder need a MIDI port to send to."}
        </Step>
        <Step
          n={4}
          state="todo"
          title="Check MIDI arrives"
          action={
            <Button size="sm" variant="outline" disabled={!s?.midi_port} onClick={() => api.testMidi()}>
              <Music className="size-3.5" /> Test note
            </Button>
          }
        >
          {lastTest
            ? `${lastTest.text}. No flash in your DAW? The port probably isn't a loopback. See MIDI.`
            : "Send a test note and watch your DAW's MIDI activity light."}
        </Step>
      </ol>
    </Section>
  );
}

function Monitor({ m }: { m: Mikro }) {
  const s = m.snapshot;
  const c = m.config!;
  const hit = s.last_hit;
  return (
    <Section title="Live" description="What the Mikro is doing right now.">
      <div className="flex flex-wrap items-start gap-6">
        <div className="grid grid-cols-4 gap-1">
          {Array.from({ length: 16 }, (_, idx) => {
            const n = padNumber(idx);
            return (
              <div key={idx} className={cn("relative size-9 overflow-hidden rounded border bg-muted/40", s.pads_on[idx] && "border-foreground")}>
                <span className="absolute inset-x-0 bottom-0 bg-foreground/80" style={{ height: `${((s.pads[idx] ?? 0) / 4095) * 100}%` }} />
                <span className="relative p-0.5 text-[9px] text-white mix-blend-difference">{n}</span>
              </div>
            );
          })}
        </div>
        <dl className="grid min-w-48 flex-1 grid-cols-[auto_1fr] gap-x-4 gap-y-2 text-xs">
          <dt className="text-muted-foreground">Last hit</dt>
          <dd className="tabular-nums">{hit ? `Pad ${hit.pad} → ${noteName(hit.note)}, velocity ${hit.velocity}` : "—"}</dd>
          <dt className="text-muted-foreground">Strip</dt>
          <dd>
            <div className="relative mt-1 h-1.5 rounded-full bg-muted">
              {s.strip > 0 && <span className="absolute top-1/2 size-3 -translate-x-1/2 -translate-y-1/2 rounded-full bg-foreground" style={{ left: `${((s.strip - 1) / 199) * 100}%` }} />}
            </div>
          </dd>
          <dt className="text-muted-foreground">Encoder</dt>
          <dd className="tabular-nums">{s.encoder > 0 ? `+${s.encoder}` : s.encoder} clicks</dd>
          <dt className="text-muted-foreground">Layer</dt>
          <dd>{s.shift ? "SHIFT" : "Normal"}</dd>
          <dt className="text-muted-foreground">Pads send</dt>
          <dd className="tabular-nums">
            {noteName(Math.min(...c.pads.notes))} – {noteName(Math.max(...c.pads.notes))}, channel {c.midi.channel}
          </dd>
        </dl>
      </div>
    </Section>
  );
}

function Activity({ m }: { m: Mikro }) {
  return (
    <Section
      title="Activity"
      description="Bindings and notes as they fire."
      action={
        <Button variant="ghost" size="sm" className="h-7 px-2 text-xs" onClick={m.clearLog} disabled={!m.log.length}>
          <Trash2 className="size-3.5" /> Clear
        </Button>
      }
    >
      <ScrollArea className="h-72 rounded-md border bg-muted/30">
        <ul className="p-2 font-mono text-[11px] leading-5">
          {m.log.length === 0 && (
            <li className="flex items-center gap-2 text-muted-foreground">
              <CircleDashed className="size-3" /> Press something on the Mikro.
            </li>
          )}
          {m.log.map((e) => (
            <li key={e.id} className="flex gap-2">
              <span className="shrink-0 text-muted-foreground">{e.time}</span>
              <span className="truncate">{e.text}</span>
            </li>
          ))}
        </ul>
      </ScrollArea>
    </Section>
  );
}

export function OverviewPage({ m, go }: { m: Mikro; go: (p: Page) => void }) {
  return (
    <>
      <PageHeader title="Overview" description="The Mikro MK3 as a MIDI controller and shortcut pad, without the Native Instruments software." />
      <div className="grid gap-4 xl:grid-cols-2">
        <div className="grid content-start gap-4">
          <Setup m={m} go={go} />
          <Monitor m={m} />
        </div>
        <Activity m={m} />
      </div>
    </>
  );
}
