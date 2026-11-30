import { useEffect, useState } from "react";
import { FolderOpen, RefreshCw, RotateCcw } from "lucide-react";
import { Button } from "@/components/ui/button";
import { PageHeader, Section } from "@/components/fields";
import type { Mikro } from "@/hooks/useMikro";
import type { AppUpdate } from "@/hooks/useAppUpdate";
import { api } from "@/lib/api";
import type { About } from "@/lib/types";

export function AboutPage({ m, upd }: { m: Mikro; upd: AppUpdate }) {
  const [about, setAbout] = useState<About | null>(null);
  const [confirmReset, setConfirmReset] = useState(false);
  useEffect(() => {
    api.about().then(setAbout);
  }, []);
  useEffect(() => {
    if (!confirmReset) return;
    const t = setTimeout(() => setConfirmReset(false), 4000);
    return () => clearTimeout(t);
  }, [confirmReset]);
  const dev = m.status?.device;

  return (
    <>
      <PageHeader title="About" />
      <div className="grid gap-4 xl:grid-cols-2">
        <Section title="Mikro MK3 Host">
          <dl className="grid grid-cols-[auto_1fr] gap-x-6 gap-y-2 text-xs">
            <dt className="text-muted-foreground">Version</dt>
            <dd className="font-mono">{about?.version ?? "…"}</dd>
            <dt className="text-muted-foreground">Runtime</dt>
            <dd className="font-mono">Tauri {about?.tauri ?? "…"}</dd>
            <dt className="text-muted-foreground">Device</dt>
            <dd className="font-mono">
              {dev?.state === "connected" ? `Maschine Mikro MK3 · 17CC:1700${dev.serial ? ` · ${dev.serial}` : ""}` : "not connected"}
            </dd>
          </dl>
          <div className="mt-4 flex flex-wrap items-center gap-3">
            <Button variant="outline" size="sm" onClick={upd.recheck}>
              <RefreshCw className="size-3.5" /> Check for updates
            </Button>
            <span className="text-xs text-muted-foreground">{upd.status}</span>
          </div>
          <p className="mt-4 text-xs leading-relaxed text-muted-foreground">
            Talks to the Mikro MK3 directly over its HID interface in native mode. It only sends the LED and display reports and never writes to
            firmware. Its only network connection is the update check, which reads the latest release from GitHub when it starts. It collects no telemetry.
          </p>
          <p className="mt-2 text-xs leading-relaxed text-muted-foreground">
            Not affiliated with Native Instruments. Maschine is a trademark of Native Instruments GmbH.
          </p>
        </Section>

        <Section title="Settings file" description="Plain TOML. Edit it by hand if you like; the app picks up changes as soon as you save.">
          <code className="block break-all rounded-md bg-muted px-2 py-1.5 font-mono text-[11px]">{about?.config_path ?? m.status?.config_path}</code>
          <div className="mt-3 flex flex-wrap gap-2">
            <Button variant="outline" size="sm" onClick={() => api.revealConfig()}>
              <FolderOpen className="size-3.5" /> Show in Explorer
            </Button>
            <Button
              variant={confirmReset ? "destructive" : "outline"}
              size="sm"
              onClick={() => {
                if (!confirmReset) return setConfirmReset(true);
                setConfirmReset(false);
                m.resetDefaults();
              }}
            >
              <RotateCcw className="size-3.5" /> {confirmReset ? "Click again to reset everything" : "Reset to defaults"}
            </Button>
          </div>
          {!!m.status?.config_warnings.length && (
            <ul className="mt-3 grid gap-1 text-xs text-amber-600 dark:text-amber-400">
              {m.status.config_warnings.map((w, i) => (
                <li key={i}>{w}</li>
              ))}
            </ul>
          )}
        </Section>
      </div>
    </>
  );
}
