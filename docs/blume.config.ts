import { defineConfig } from "blume";

export default defineConfig({
  title: "ratatuix",
  description:
    "React and SolidJS bindings for ratatui. Render reactive component trees directly into a terminal through a native Rust renderer.",
  logo: {
    text: "ratatuix",
    href: "/",
  },
  content: {
    root: "content/docs",
  },
  github: {
    owner: "tarkaworks",
    repo: "ratatuix",
    branch: "main",
    dir: "docs",
  },
  theme: {
    accent: "teal",
    radius: "sm",
    mode: "system",
    fonts: {
      mono: "ibm-plex-mono",
    },
  },
  navigation: {
    sidebar: {
      display: "group",
    },
    featured: [
      {
        label: "Releases",
        href: "https://github.com/tarkaworks/ratatuix/releases",
        icon: "tag",
      },
    ],
  },
  markdown: {
    code: {
      icons: true,
    },
  },
  lastModified: true,
  toc: {
    minHeadingLevel: 2,
    maxHeadingLevel: 3,
  },
});
