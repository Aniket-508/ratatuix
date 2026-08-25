import { existsSync, readdirSync, readFileSync, statSync } from "node:fs"
import { dirname, extname, resolve } from "node:path"

const root = process.cwd()
const ignoredDirectories = new Set([".git", "node_modules", "target", "dist"])
const markdownFiles = []

function collect(directory) {
  for (const entry of readdirSync(directory, { withFileTypes: true })) {
    if (entry.isDirectory() && ignoredDirectories.has(entry.name)) continue
    const path = resolve(directory, entry.name)
    if (entry.isDirectory()) collect(path)
    else if (extname(entry.name) === ".md") markdownFiles.push(path)
  }
}

collect(root)

const failures = []
const markdownLink = /!?\[[^\]]*\]\(([^)]+)\)/g
for (const file of markdownFiles) {
  const source = readFileSync(file, "utf8")
  for (const match of source.matchAll(markdownLink)) {
    const rawTarget = match[1].trim().replace(/^<|>$/g, "")
    if (
      rawTarget.length === 0 ||
      rawTarget.startsWith("#") ||
      /^[a-z][a-z0-9+.-]*:/i.test(rawTarget)
    ) {
      continue
    }

    const pathPart = rawTarget.split("#", 1)[0].split("?", 1)[0]
    const target = resolve(dirname(file), decodeURIComponent(pathPart))
    if (!existsSync(target)) {
      failures.push(`${file.slice(root.length + 1)}: missing ${rawTarget}`)
      continue
    }
    if (statSync(target).isDirectory() && !existsSync(resolve(target, "README.md"))) {
      failures.push(`${file.slice(root.length + 1)}: directory ${rawTarget} has no README.md`)
    }
  }
}

if (failures.length > 0) {
  console.error(failures.join("\n"))
  process.exitCode = 1
} else {
  console.log(`Checked ${markdownFiles.length} Markdown files`)
}
