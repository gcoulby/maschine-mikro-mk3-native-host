import { AlertTriangle, Cable, Keyboard, Music2, Save, Undo2 } from "lucide-react";
import { Badge } from "@/components/ui/badge";
import { Button } from "@/components/ui/button";
import { Tabs, TabsContent, TabsList, TabsTrigger } from "@/components/ui/tabs";
import { ControlsPanel } from "@/components/ControlsPanel";
import { LiveView } from "@/components/LiveView";
import { PadsPanel } from "@/components/PadsPanel";
import { SettingsPanel } from "@/components/SettingsPanel";
import { StripEncoderPanel } from "@/components/StripEncoderPanel";
import { useMikro } from "@/hooks/useMikro";
import type { StatusInfo } from "@/lib/types";
import { cn } from "@/lib/utils";

function DeviceBadge({ status }: { status: StatusInfo | null }) {
  const d = status?.device;
  const [text, tone] =
    d?.state === "connected"
      ? ["Mikro MK3 connected", "bg-emerald-500"]
      : d?.state === "busy"
        ? ["Mikro MK3 busy", "bg-amber-500"]
        : ["Waiting for Mikro MK3", "bg-muted-foreground/50"];
  return (
    <Badge variant="outline" className="gap-1.5 font-normal" title={d?.state === "busy" ? d.error : undefined}>
      <span className={cn("size-2 rounded-full", tone)} />
      {text}
    </Badge>
  );
}

function MidiBadge({ status }: { status: StatusInfo | null }) {
  const ok = !!status?.midi_port;
  return (
    <Badge variant="outline" className="max-w-[260px] gap-1.5 font-normal" title={status?.midi_error ?? status?.midi_port ?? ""}>
      <Music2 className={cn("size-3", ok ? "text-foreground" : "text-muted-foreground")} />
      <span className="truncate">{ok ? status!.midi_port : "No MIDI port"}</span>
    </Badge>
  );
}

function Notices({ m }: { m: ReturnType<typeof useMikro> }) {
  const s = m.status;
  const items: { tone: "warn" | "info"; text: string }[] = [];
  if (s?.device.state === "busy")
    items.push({ tone: "warn", text: `The Mikro is present but couldn't be opened: ${s.device.error}. Another program may have it exclusively.` });
  if (s?.ni_apps.length)
    items.push({ tone: "warn", text: `${s.ni_apps.join(", ")} is running and will overwrite the Mikro's lights and screen. Close it to use this app.` });
  if (s && !s.midi_port && m.draft?.midi.port)
    items.push({ tone: "info", text: `MIDI: ${s.midi_error ?? "not connected"}. Pick a port under Settings.` });
  for (const w of s?.config_warnings ?? []) items.push({ tone: "info", text: `Config: ${w}` });
  if (m.diskChanged) items.push({ tone: "info", text: "The config file changed on disk while you had unsaved edits. Save to overwrite it, or Discard to load it." });
  if (m.saveError) items.push({ tone: "warn", text: `Save failed: ${m.saveError}` });
  if (!items.length) return null;
  return (
    <div className="grid gap-2">
      {items.map((n, i) => (
        <div
          key={i}
          className={cn(
            "flex items-start gap-2 rounded-md border px-3 py-2 text-xs",
            n.tone === "warn" ? "border-amber-500/40 bg-amber-500/10" : "bg-muted/40",
          )}
        >
          <AlertTriangle className={cn("mt-0.5 size-3.5 shrink-0", n.tone === "warn" ? "text-amber-600" : "text-muted-foreground")} />
          <span>{n.text}</span>
        </div>
      ))}
    </div>
  );
}

export default function App() {
  const m = useMikro();

  return (
    <div className="flex h-screen flex-col bg-background text-foreground">
      <header className="flex items-center gap-3 border-b px-5 py-3">
        <div className="flex items-center gap-2">
          <div className="grid size-7 grid-cols-2 gap-0.5 rounded-md bg-foreground p-1">
            {[1, 0, 0, 1].map((on, i) => (
              <span key={i} className={cn("rounded-[2px]", on ? "bg-background" : "bg-background/30")} />
            ))}
          </div>
          <div className="leading-tight">
            <div className="text-sm font-semibold">Mikro MK3</div>
            <div className="text-[11px] text-muted-foreground">native mode · no NI software required</div>
          </div>
        </div>
        <div className="ml-auto flex items-center gap-2">
          <DeviceBadge status={m.status} />
          <MidiBadge status={m.status} />
        </div>
      </header>

      {!m.draft ? (
        <div className="grid flex-1 place-items-center text-sm text-muted-foreground">Loading…</div>
      ) : (
        <Tabs defaultValue="live" className="flex min-h-0 flex-1 flex-col gap-0">
          <div className="flex items-center gap-3 border-b px-5 py-2">
            <TabsList>
              <TabsTrigger value="live"><Cable className="size-3.5" /> Live</TabsTrigger>
              <TabsTrigger value="pads">Pads</TabsTrigger>
              <TabsTrigger value="controls"><Keyboard className="size-3.5" /> Controls</TabsTrigger>
              <TabsTrigger value="strip">Strip & encoder</TabsTrigger>
              <TabsTrigger value="settings">Settings</TabsTrigger>
            </TabsList>
            <div className={cn("ml-auto flex items-center gap-2 transition-opacity", m.dirty ? "opacity-100" : "pointer-events-none opacity-0")}>
              <span className="text-xs text-muted-foreground">Unsaved changes</span>
              <Button variant="ghost" size="sm" onClick={m.discard}>
                <Undo2 className="size-3.5" /> Discard
              </Button>
              <Button size="sm" onClick={m.save}>
                <Save className="size-3.5" /> Save
              </Button>
            </div>
          </div>
          <main className="min-h-0 flex-1 overflow-y-auto">
            <div className="mx-auto grid max-w-6xl gap-4 p-5">
              <Notices m={m} />
              <TabsContent value="live"><LiveView m={m} /></TabsContent>
              <TabsContent value="pads"><PadsPanel m={m} /></TabsContent>
              <TabsContent value="controls"><ControlsPanel m={m} /></TabsContent>
              <TabsContent value="strip"><StripEncoderPanel m={m} /></TabsContent>
              <TabsContent value="settings"><SettingsPanel m={m} /></TabsContent>
            </div>
          </main>
        </Tabs>
      )}
    </div>
  );
}
