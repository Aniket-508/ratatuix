import { tegami } from "tegami"
import { runCli } from "tegami/cli"
import { github } from "tegami/plugins/github"

const paper = tegami<"ratatuix">({
  npm: {
    updateLockFile: true,
  },
  groups: {
    ratatuix: {
      syncBump: true,
      syncGitTag: true,
    },
  },
  packages: {
    "@ratatuix/native": { group: "ratatuix" },
    "@ratatuix/react": { group: "ratatuix" },
    "@ratatuix/solid": { group: "ratatuix" },
  },
  plugins: [
    github({
      repo: "tarkaworks/ratatuix",
      versionPr: {
        base: "main",
      },
    }),
  ],
})

await runCli(paper)
