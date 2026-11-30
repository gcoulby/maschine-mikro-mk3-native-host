import { useCallback, useEffect, useState } from "react";
import { check, type Update } from "@tauri-apps/plugin-updater";
import { relaunch } from "@tauri-apps/plugin-process";

/** The app's only network call: the latest GitHub release's latest.json (signed, checked against the built-in public key). */
export function useAppUpdate() {
  const [update, setUpdate] = useState<Update | null>(null);
  const [status, setStatus] = useState("");
  const [busy, setBusy] = useState(false);
  const [error, setError] = useState<string | null>(null);

  const recheck = useCallback(() => {
    // Dev builds have no release to compare against.
    if (import.meta.env.DEV && !(window as { __MIKRO_DEMO__?: boolean }).__MIKRO_DEMO__) return setStatus("Update checks are off in dev builds.");
    setStatus("Checking for updates…");
    check()
      .then((u) => {
        setUpdate(u);
        setStatus(u ? `Version ${u.version} is available.` : "You are up to date.");
      })
      .catch((e) => setStatus(`Update check failed: ${String(e)}`));
  }, []);

  useEffect(recheck, [recheck]);

  const install = useCallback(async () => {
    if (!update) return;
    setBusy(true);
    setError(null);
    try {
      await update.downloadAndInstall();
      await relaunch();
    } catch (e) {
      setError(`Could not update: ${String(e)}. Download the latest installer from GitHub instead.`);
      setBusy(false);
    }
  }, [update]);

  return { update, status, busy, error, recheck, install };
}

export type AppUpdate = ReturnType<typeof useAppUpdate>;
