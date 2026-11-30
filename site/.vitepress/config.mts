import { defineConfig } from "vitepress";

const repo = "https://github.com/gcoulby/maschine-mikro-mk3-native-host";

export default defineConfig({
  title: "Mikro MK3 Host",
  description: "The Maschine Mikro MK3 as a Maschine-style MIDI controller for any DAW, VCV Rack or synth.",
  base: "/maschine-mikro-mk3-native-host/",
  cleanUrls: true,
  lastUpdated: true,
  head: [["meta", { name: "theme-color", content: "#f5a524" }]],
  themeConfig: {
    nav: [
      { text: "Manual", link: "/guide/quick-start" },
      { text: "Controls", link: "/guide/controls" },
      { text: "Download", link: `${repo}/releases/latest` },
    ],
    sidebar: [
      {
        text: "Getting started",
        items: [
          { text: "Quick start", link: "/guide/quick-start" },
          { text: "The controls", link: "/guide/controls" },
        ],
      },
      {
        text: "Playing",
        items: [
          { text: "Pad modes", link: "/guide/pad-modes" },
          { text: "Sequencer", link: "/guide/sequencer" },
          { text: "SHIFT + pads", link: "/guide/shift-pads" },
          { text: "Control, AUTO and LOCK", link: "/guide/control" },
        ],
      },
      {
        text: "Setting up",
        items: [
          { text: "MIDI routing", link: "/guide/midi" },
          { text: "Lights", link: "/guide/lights" },
          { text: "The app", link: "/guide/app" },
          { text: "Troubleshooting", link: "/guide/troubleshooting" },
        ],
      },
    ],
    socialLinks: [{ icon: "github", link: repo }],
    editLink: { pattern: `${repo}/edit/master/site/:path`, text: "Edit this page on GitHub" },
    search: { provider: "local" },
    outline: { level: [2, 3] },
    footer: {
      message: "Made with AI. The Mikro’s firmware is never touched. Not affiliated with Native Instruments; Maschine is a trademark of Native Instruments GmbH.",
      copyright: "MIT licence",
    },
  },
  // Screenshots live in docs/screenshots (made by tools/screenshots.mjs) and are imported from there.
  vite: { server: { fs: { allow: [".."] } } },
});
