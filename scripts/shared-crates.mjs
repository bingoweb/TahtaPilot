// tp-protocol, tp-signing and tp-update are built by two workspaces (board/
// and server/, ADR 0023), so they cannot inherit from board/Cargo.toml. This step keeps
// their package values and dependency versions equal to the board
// workspace's, so a version bump there cannot leave a second copy behind.
import { readFileSync } from 'node:fs'
import { join } from 'node:path'

const root = join(import.meta.dirname, '..')
const read = (p) => readFileSync(join(root, p), 'utf8').replaceAll('\r\n', '\n')

/** `name = value` lines of one `[section]`, as name -> raw value. */
function section(text, name) {
  const out = new Map()
  let inside = false
  for (const line of text.split('\n')) {
    const head = line.match(/^\[(.+)\]\s*$/)
    if (head) {
      inside = head[1] === name
      continue
    }
    const kv = inside && line.match(/^([A-Za-z0-9_-]+)\s*=\s*(.+?)\s*$/)
    if (kv) out.set(kv[1], kv[2])
  }
  return out
}

/** The version of a dependency value: `"1.2"` or `{ version = "1.2", ... }`. */
const version = (raw) => (raw.match(/^"([^"]+)"$/) ?? raw.match(/version\s*=\s*"([^"]+)"/) ?? [])[1]

const board = read('board/Cargo.toml')
const deps = section(board, 'workspace.dependencies')
const pkg = section(board, 'workspace.package')
const problems = []
for (const crate of ['tp-protocol', 'tp-signing', 'tp-update']) {
  const manifest = read(`board/crates/${crate}/Cargo.toml`)
  const own = section(manifest, 'package')
  for (const key of ['version', 'edition', 'rust-version', 'license']) {
    if (own.get(key) !== pkg.get(key)) problems.push(`${crate}: ${key} ${own.get(key)} != workspace ${pkg.get(key)}`)
  }
  for (const [name, raw] of section(manifest, 'dependencies')) {
    if (raw.includes('path =')) continue
    const want = deps.get(name)
    // Absent from the workspace: only this crate uses it, one version.
    if (want !== undefined && version(raw) !== version(want)) {
      problems.push(`${crate}: ${name} ${version(raw)} != workspace ${version(want)}`)
    }
  }
}
if (problems.length) {
  console.error(problems.join('\n'))
  process.exit(1)
}
