import type { ComponentType, ReactNode } from "react";
import { BookOpen, Bug, Cable, Drum, ExternalLink, Gamepad2, Grid3x3, LifeBuoy, ListOrdered, Newspaper, Rocket } from "lucide-react";
import { openUrl } from "@tauri-apps/plugin-opener";
import { PageHeader, Section } from "@/components/fields";

const DOCS = "https://gcoulby.github.io/maschine-mikro-mk3-native-host";
const REPO = "https://github.com/gcoulby/maschine-mikro-mk3-native-host";

const open = (url: string) => void openUrl(url).catch(() => {});

const GUIDES: { title: string; text: string; path: string; icon: ComponentType<{ className?: string }> }[] = [
  { title: "Quick start", text: "Install, close Maschine, make a MIDI port, test.", path: "/guide/quick-start", icon: Rocket },
  { title: "The controls", text: "Click any control on a map of the Mikro to see what it does.", path: "/guide/controls", icon: Gamepad2 },
  { title: "Pad modes", text: "Pads, Keyboard, Chords and Step, and what the encoder edits in each.", path: "/guide/pad-modes", icon: Grid3x3 },
  { title: "Sequencer", text: "Recording, step editing, patterns, groups and scenes.", path: "/guide/sequencer", icon: Drum },
  { title: "SHIFT + pads", text: "Undo, quantize, nudge, copy, paste and transpose.", path: "/guide/shift-pads", icon: ListOrdered },
  { title: "MIDI routing", text: "Which notes go out on which channel.", path: "/guide/midi", icon: Cable },
];

const SHIFT_PADS: [string, string][] = [
  ["13", "Semitone −"], ["14", "Semitone +"], ["15", "Octave −"], ["16", "Octave +"],
  ["9", "Clear"], ["10", "Clear auto"], ["11", "Copy"], ["12", "Paste"],
  ["5", "Quantize"], ["6", "Quantize 50%"], ["7", "Nudge left"], ["8", "Nudge right"],
  ["1", "Undo"], ["2", "Redo"], ["3", "Undo"], ["4", "Redo"],
];

const FIXES: [string, ReactNode][] = [
  ["Lights or screen get overwritten", "Maschine 2 or Controller Editor is running. Close it."],
  ["No MIDI in the DAW", "Pick the same port here (MIDI page) and in the DAW, then press Test note on the Overview page."],
  ["Key shortcuts do nothing", "They pause while this window is in front. Click into your DAW."],
  ["Screen says MIDI MODE", "Press SHIFT + MASCHINE to go back."],
  ["Hits feel too soft or hard", "Tune the curve and thresholds on the Pad feel page."],
];

function LinkCard({ title, text, icon: Icon, onClick }: { title: string; text: string; icon: ComponentType<{ className?: string }>; onClick: () => void }) {
  return (
    <button
      type="button"
      onClick={onClick}
      className="group flex items-start gap-3 rounded-lg border bg-card p-3 text-left transition-colors hover:bg-accent"
    >
      <Icon className="mt-0.5 size-4 shrink-0 text-muted-foreground group-hover:text-foreground" />
      <span className="min-w-0">
        <span className="flex items-center gap-1 text-sm font-medium">
          {title} <ExternalLink className="size-3 opacity-0 transition-opacity group-hover:opacity-60" />
        </span>
        <span className="block text-xs text-muted-foreground">{text}</span>
      </span>
    </button>
  );
}

export function HelpPage() {
  return (
    <>
      <PageHeader title="Help" description="The manual, a quick reference, and where to ask when something isn't right." />
      <div className="grid gap-4">
        <Section title="Manual" description="Opens in your browser.">
          <div className="grid gap-2 sm:grid-cols-2 xl:grid-cols-3">
            {GUIDES.map((g) => (
              <LinkCard key={g.path} title={g.title} text={g.text} icon={g.icon} onClick={() => open(DOCS + g.path)} />
            ))}
          </div>
        </Section>

        <div className="grid gap-4 xl:grid-cols-2">
          <Section title="SHIFT + pads" description="Hold SHIFT on the Mikro; the screen lists these too.">
            <div className="grid max-w-md grid-cols-4 gap-1.5">
              {SHIFT_PADS.map(([n, f]) => (
                <div key={n} className="rounded-md border bg-muted/40 px-2 py-1.5">
                  <div className="text-[10px] font-semibold text-muted-foreground">{n}</div>
                  <div className="text-xs leading-tight">{f}</div>
                </div>
              ))}
            </div>
          </Section>

          <Section title="Common fixes">
            <dl className="grid gap-2.5 text-xs">
              {FIXES.map(([q, a]) => (
                <div key={q}>
                  <dt className="font-medium">{q}</dt>
                  <dd className="text-muted-foreground">{a}</dd>
                </div>
              ))}
            </dl>
            <button type="button" className="mt-3 text-xs underline underline-offset-2" onClick={() => open(`${DOCS}/guide/troubleshooting`)}>
              All troubleshooting
            </button>
          </Section>
        </div>

        <Section title="More">
          <div className="grid gap-2 sm:grid-cols-2 xl:grid-cols-4">
            <LinkCard title="Full manual" text="Every page, with search." icon={BookOpen} onClick={() => open(DOCS + "/")} />
            <LinkCard title="What's new" text="Release notes for each version." icon={Newspaper} onClick={() => open(`${REPO}/releases`)} />
            <LinkCard title="Report a problem" text="Say what you pressed and what the Activity log shows." icon={Bug} onClick={() => open(`${REPO}/issues/new`)} />
            <LinkCard title="Get loopMIDI" text="A virtual MIDI port for Windows." icon={LifeBuoy} onClick={() => open("https://www.tobias-erichsen.de/software/loopmidi.html")} />
          </div>
        </Section>
      </div>
    </>
  );
}
