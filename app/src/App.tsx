import { useCallback, useState, type ComponentType, type ReactNode } from "react";
import { ArrowUpCircle, Cable, LifeBuoy, Drum, Gauge, Grid3x3, Info, Keyboard, LayoutDashboard, Lightbulb, TriangleAlert } from "lucide-react";
import { Button } from "@/components/ui/button";
import { useAppUpdate, type AppUpdate } from "@/hooks/useAppUpdate";
import { useMikro, type Mikro } from "@/hooks/useMikro";
import { AboutPage } from "@/pages/AboutPage";
import { HelpPage } from "@/pages/HelpPage";
import { LightsPage } from "@/pages/LightsPage";
import { MappingPage, type Selection } from "@/pages/MappingPage";
import { MidiPage } from "@/pages/MidiPage";
import { OverviewPage } from "@/pages/OverviewPage";
import { PadFeelPage } from "@/pages/PadFeelPage";
import { PerformPage } from "@/pages/PerformPage";
import { cn } from "@/lib/utils";

export type Page = "overview" | "perform" | "mapping" | "pads" | "midi" | "lights" | "help" | "about";

const NAV: { id: Page; label: string; icon: ComponentType<{ className?: string }> }[] = [
  { id: "overview", label: "Overview", icon: LayoutDashboard },
  { id: "perform", label: "Perform", icon: Drum },
  { id: "mapping", label: "Mapping", icon: Grid3x3 },
  { id: "pads", label: "Pad feel", icon: Gauge },
  { id: "midi", label: "MIDI", icon: Cable },
  { id: "lights", label: "Lights", icon: Lightbulb },
];

const PAGE_KEY = "mikro.page";
function initialPage(): Page {
  try {
    const p = localStorage.getItem(PAGE_KEY) as Page | null;
    if (p && (NAV.some((n) => n.id === p) || p === "about" || p === "help")) return p;
  } catch {
    /* storage unavailable */
  }
  return "overview";
}

function Logo() {
  return (
    <div className="grid size-7 grid-cols-2 gap-0.5 rounded-md bg-foreground p-1">
      {[1, 0, 0, 1].map((on, i) => (
        <span key={i} className={cn("rounded-[2px]", on ? "bg-background" : "bg-background/30")} />
      ))}
    </div>
  );
}

function NavItem({ active, onClick, icon: Icon, label, alert }: {
  active: boolean;
  onClick: () => void;
  icon: ComponentType<{ className?: string }>;
  label: string;
  alert?: boolean;
}) {
  return (
    <button
      type="button"
      onClick={onClick}
      className={cn(
        "flex h-8 w-full items-center gap-2.5 rounded-md px-2.5 text-sm transition-colors",
        active ? "bg-sidebar-accent font-medium text-sidebar-accent-foreground" : "text-muted-foreground hover:bg-sidebar-accent/60 hover:text-foreground",
      )}
    >
      <Icon className="size-4" />
      <span className="flex-1 text-left">{label}</span>
      {alert && <span className="size-1.5 rounded-full bg-amber-500" />}
    </button>
  );
}

function StatusLine({ ok, warn, children, title }: { ok: boolean; warn?: boolean; children: ReactNode; title?: string }) {
  return (
    <div className="flex min-w-0 items-center gap-2" title={title}>
      <span className={cn("size-1.5 shrink-0 rounded-full", ok ? "bg-emerald-500" : warn ? "bg-amber-500" : "bg-muted-foreground/40")} />
      <span className="truncate">{children}</span>
    </div>
  );
}

function Sidebar({ m, page, go }: { m: Mikro; page: Page; go: (p: Page) => void }) {
  const s = m.status;
  const dev = s?.device;
  const setupIncomplete = dev?.state !== "connected" || !!s?.ni_apps.length || !s?.midi_port;
  return (
    <aside className="flex w-52 shrink-0 flex-col border-r bg-sidebar">
      <div className="flex items-center gap-2.5 px-4 pt-4 pb-5">
        <Logo />
        <div className="leading-tight">
          <div className="text-sm font-semibold">Mikro MK3</div>
          <div className="text-[11px] text-muted-foreground">Host</div>
        </div>
      </div>
      <nav className="grid gap-0.5 px-2">
        {NAV.map((n) => (
          <NavItem
            key={n.id}
            active={page === n.id}
            onClick={() => go(n.id)}
            icon={n.icon}
            label={n.label}
            alert={(n.id === "overview" && setupIncomplete && page !== "overview") || (n.id === "midi" && !s?.midi_port)}
          />
        ))}
      </nav>

      <div className="mt-auto grid gap-3 px-2 pb-3">
        <div className="grid gap-1.5 rounded-md border bg-background/50 px-2.5 py-2 text-[11px] text-muted-foreground">
          <StatusLine ok={dev?.state === "connected"} warn={dev?.state === "busy"} title={dev?.state === "busy" ? dev.error : undefined}>
            {dev?.state === "connected" ? "Mikro connected" : dev?.state === "busy" ? "Mikro busy" : "Waiting for Mikro"}
          </StatusLine>
          <StatusLine ok={!!s?.midi_port} warn={!s?.midi_port && !!m.config?.midi.port} title={s?.midi_error ?? undefined}>
            {s?.midi_port ? `MIDI → ${s.midi_port}` : "No MIDI output"}
          </StatusLine>
          <StatusLine ok={m.saveState === "saved"} warn={m.saveState === "error"} title={m.saveError ?? undefined}>
            {m.saveState === "saved" ? "Changes saved" : m.saveState === "pending" ? "Saving…" : "Couldn't save"}
          </StatusLine>
          {s?.keys_paused && (
            <div className="flex items-start gap-2 border-t pt-1.5" title="So pressing a bound button selects it here instead of typing into this window. MIDI still flows.">
              <Keyboard className="mt-px size-3 shrink-0" />
              <span>Key output paused while this window is in front</span>
            </div>
          )}
        </div>
        <NavItem active={page === "help"} onClick={() => go("help")} icon={LifeBuoy} label="Help" />
        <NavItem active={page === "about"} onClick={() => go("about")} icon={Info} label="About" />
      </div>
    </aside>
  );
}

/** Problems worth interrupting any page for. */
function Banner({ m }: { m: Mikro }) {
  const s = m.status;
  const items: string[] = [];
  if (s?.ni_apps.length) items.push(`${s.ni_apps.join(", ")} is running and will overwrite the Mikro's lights and screen. Close it to use this app.`);
  if (s?.device.state === "busy") items.push(`The Mikro was found but couldn't be opened: ${s.device.error}`);
  if (m.saveError) items.push(`Settings couldn't be saved: ${m.saveError}`);
  if (!items.length) return null;
  return (
    <div className="grid gap-2 border-b border-amber-500/30 bg-amber-500/10 px-6 py-2">
      {items.map((t, i) => (
        <div key={i} className="flex items-start gap-2 text-xs">
          <TriangleAlert className="mt-0.5 size-3.5 shrink-0 text-amber-600 dark:text-amber-400" />
          <span>{t}</span>
        </div>
      ))}
    </div>
  );
}

/** Shown when a newer release is out. Installing restarts the app, so it waits for a click. */
function UpdateBanner({ u }: { u: AppUpdate }) {
  if (!u.update && !u.error) return null;
  return (
    <div className="flex items-center justify-between gap-3 border-b border-primary/30 bg-primary/5 px-6 py-2 text-xs">
      <span>{u.error ?? `Mikro MK3 Host ${u.update!.version} is available. The app restarts to update.`}</span>
      {u.update && (
        <Button size="sm" className="h-7" disabled={u.busy} onClick={u.install}>
          <ArrowUpCircle className="size-3.5" /> {u.busy ? "Updating…" : "Update and restart"}
        </Button>
      )}
    </div>
  );
}

export default function App() {
  const m = useMikro();
  const upd = useAppUpdate();
  const [page, setPage] = useState<Page>(initialPage);
  const [selected, setSelected] = useState<Selection | null>(null);
  const go = useCallback((p: Page) => {
    setPage(p);
    try {
      localStorage.setItem(PAGE_KEY, p);
    } catch {
      /* storage unavailable */
    }
  }, []);

  return (
    <div className="flex h-screen bg-background text-foreground">
      <Sidebar m={m} page={page} go={go} />
      <div className="flex min-w-0 flex-1 flex-col">
        <Banner m={m} />
        <UpdateBanner u={upd} />
        <main className="min-h-0 flex-1 overflow-y-auto">
          <div className="mx-auto max-w-6xl px-6 py-5">
            {!m.config ? (
              <div className="grid h-64 place-items-center text-sm text-muted-foreground">Loading…</div>
            ) : page === "overview" ? (
              <OverviewPage m={m} go={go} />
            ) : page === "perform" ? (
              <PerformPage m={m} />
            ) : page === "mapping" ? (
              <MappingPage m={m} selected={selected} onSelect={setSelected} />
            ) : page === "pads" ? (
              <PadFeelPage m={m} />
            ) : page === "midi" ? (
              <MidiPage m={m} />
            ) : page === "lights" ? (
              <LightsPage m={m} />
            ) : page === "help" ? (
              <HelpPage />
            ) : (
              <AboutPage m={m} upd={upd} />
            )}
          </div>
        </main>
      </div>
    </div>
  );
}
