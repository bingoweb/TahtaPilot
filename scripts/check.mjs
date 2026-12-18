// `pnpm check` — the Definition of Done gate (AGENTS.md §7).
// Same behaviour on Windows and Linux. `--fast` skips cargo clippy.
import { spawnSync } from 'node:child_process'
import { existsSync, mkdirSync } from 'node:fs'
import { delimiter, join } from 'node:path'

const root = join(import.meta.dirname, '..')
const fast = process.argv.includes('--fast')

function findModernTara() {
  if (process.env.MODERN_TARA && existsSync(process.env.MODERN_TARA)) return process.env.MODERN_TARA
  const exe = process.platform === 'win32' ? 'modern-tara.exe' : 'modern-tara'
  for (const dir of (process.env.PATH ?? '').split(delimiter)) {
    if (!dir) continue
    const candidate = join(dir, exe)
    if (existsSync(candidate)) return candidate
  }
  if (process.platform === 'win32' && process.env.LOCALAPPDATA) {
    const candidate = join(process.env.LOCALAPPDATA, 'Programs', 'modern-tara', 'modern-tara.exe')
    if (existsSync(candidate)) return candidate
  }
  return null
}

const modernTara = findModernTara()
const modernReport = join(root, 'var', 'modern-tara.json')
const inCi = process.env.GITHUB_ACTIONS === 'true'
// Bundled C (SQLite, aws-lc) in server/: a global MinGW `CC` on a Windows
// development machine builds objects the MSVC linker cannot use, so those
// steps run without it and the cc crate finds MSVC itself.
const cEnv = { ...process.env }
if (process.platform === 'win32') delete cEnv.CC

/** @type {{name: string, cmd: string, args: string[], cwd?: string, emptyStdout?: boolean, skip?: boolean, skipNote?: string, noShell?: boolean, summaryOnly?: boolean}[]} */
const steps = [
  { name: 'release notes', cmd: 'node', args: ['--test', 'scripts/release-notes.test.mjs'] },
  { name: 'guards (AGENTS.md rules)', cmd: 'node', args: ['scripts/guards.mjs'] },
  { name: 'modern-tara (değişen satırlar)', cmd: modernTara ?? 'modern-tara', args: ['scan', '--repo', root, '--gate', '--json', modernReport], skip: inCi, skipNote: 'CI eylemi denetledi, atlandı', noShell: true, summaryOnly: true },
  { name: 'gofmt', cmd: 'gofmt', args: ['-l', 'cmd', 'internal'], emptyStdout: true },
  { name: 'go vet', cmd: 'go', args: ['vet', './...'] },
  { name: 'govulncheck', cmd: 'go', args: ['tool', 'govulncheck', './...'], skip: fast },
  { name: fast ? 'go test' : 'go test -race', cmd: 'go', args: fast ? ['test', './...'] : ['test', '-race', '-count=1', './...'] },
  { name: 'contracts (JSON Schema)', cmd: 'node', args: ['scripts/validate-contracts.mjs'] },
  { name: 'tsc (all packages)', cmd: 'pnpm', args: ['-r', '--if-present', 'typecheck'] },
  { name: 'vitest (all packages)', cmd: 'pnpm', args: ['-r', '--if-present', 'test'] },
  // Rust board workspace (ADR 0019, Faz 5): shared protocol and signing crates.
  { name: 'cargo fmt (board)', cmd: 'cargo', args: ['fmt', '--all', '--check', '--manifest-path', 'board/Cargo.toml'] },
  {
    name: 'cargo clippy (board)',
    cmd: 'cargo',
    args: ['clippy', '--workspace', '--all-targets', '--locked', '--manifest-path', 'board/Cargo.toml', '--', '-D', 'warnings'],
    skip: fast,
  },
  { name: 'cargo test (board)', cmd: 'cargo', args: ['test', '--workspace', '--locked', '--manifest-path', 'board/Cargo.toml'] },
  // Fly.io fallback entry (infra/fly-edge, ADR 0006).
  { name: 'cargo fmt (fly-edge)', cmd: 'cargo', args: ['fmt', '--check', '--manifest-path', 'infra/fly-edge/Cargo.toml'] },
  {
    name: 'cargo clippy (fly-edge)',
    cmd: 'cargo',
    args: ['clippy', '--all-targets', '--locked', '--manifest-path', 'infra/fly-edge/Cargo.toml', '--', '-D', 'warnings'],
    skip: fast,
  },
  { name: 'cargo test (fly-edge)', cmd: 'cargo', args: ['test', '--locked', '--manifest-path', 'infra/fly-edge/Cargo.toml'] },
  // Rust server and the computer's tunnel end (server/, decision 2026-12-17).
  { name: 'shared crates match board/', cmd: 'node', args: ['scripts/shared-crates.mjs'] },
  { name: 'cargo fmt (server)', cmd: 'cargo', args: ['fmt', '--all', '--check', '--manifest-path', 'server/Cargo.toml'], env: cEnv },
  {
    name: 'cargo clippy (server)',
    cmd: 'cargo',
    args: ['clippy', '--workspace', '--all-targets', '--locked', '--manifest-path', 'server/Cargo.toml', '--', '-D', 'warnings'],
    env: cEnv,
    skip: fast,
  },
  { name: 'cargo test (server)', cmd: 'cargo', args: ['test', '--workspace', '--locked', '--manifest-path', 'server/Cargo.toml'], env: cEnv },
  // The board's screen on the owner's computer (ADR 0023 point 8).
  { name: 'cargo fmt (tahta-ekran)', cmd: 'cargo', args: ['fmt', '--check', '--manifest-path', 'computer/tahta-ekran/Cargo.toml'], env: cEnv },
  {
    name: 'cargo clippy (tahta-ekran)',
    cmd: 'cargo',
    args: ['clippy', '--all-targets', '--locked', '--manifest-path', 'computer/tahta-ekran/Cargo.toml', '--', '-D', 'warnings'],
    env: cEnv,
    skip: fast,
  },
  { name: 'cargo test (tahta-ekran)', cmd: 'cargo', args: ['test', '--locked', '--manifest-path', 'computer/tahta-ekran/Cargo.toml'], env: cEnv },
]

mkdirSync(join(root, 'var'), { recursive: true })
let failed = 0
for (const step of steps) {
  if (step.skip) {
    console.log(`- ${step.name}: ${step.skipNote ?? 'atlandı (--fast)'}`)
    continue
  }
  const started = Date.now()
  const r = spawnSync(step.cmd, step.args, {
    cwd: step.cwd ?? root,
    env: step.env ?? process.env,
    encoding: 'utf8',
    shell: step.noShell ? false : process.platform === 'win32',
    maxBuffer: 64 * 1024 * 1024,
  })
  const secs = ((Date.now() - started) / 1000).toFixed(1)
  const out = (step.summaryOnly ? r.stderr ?? '' : `${r.stdout ?? ''}${r.stderr ?? ''}`).trim()
  const ok = r.status === 0 && (!step.emptyStdout || (r.stdout ?? '').trim() === '')
  if (ok) {
    console.log(`✓ ${step.name} (${secs}s)`)
    if (step.summaryOnly && out) console.log(out.split('\n').map((l) => `  ${l}`).join('\n'))
  } else {
    failed++
    console.log(`✗ ${step.name} (${secs}s)`)
    if (r.error) console.log(`  ${r.error.message}`)
    if (out) console.log(out.split('\n').map((l) => `  ${l}`).join('\n'))
    if (step.summaryOnly) console.log('  Rapor: var/modern-tara.json')
  }
}

console.log(failed === 0 ? '\nHepsi geçti.' : `\n${failed} adım başarısız.`)
process.exit(failed === 0 ? 0 : 1)
