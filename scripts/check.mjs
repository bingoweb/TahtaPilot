// `pnpm check` — the Definition of Done gate (AGENTS.md §7).
// Same behaviour on Windows and Linux. `--fast` skips cargo clippy.
import { spawnSync } from 'node:child_process'
import { existsSync } from 'node:fs'
import { join } from 'node:path'

const root = join(import.meta.dirname, '..')
const fast = process.argv.includes('--fast')

/** @type {{name: string, cmd: string, args: string[], cwd?: string, emptyStdout?: boolean, skip?: boolean}[]} */
const steps = [
  { name: 'guards (AGENTS.md rules)', cmd: 'node', args: ['scripts/guards.mjs'] },
  { name: 'gofmt', cmd: 'gofmt', args: ['-l', 'cmd', 'internal'], emptyStdout: true },
  { name: 'go vet', cmd: 'go', args: ['vet', './...'] },
  { name: fast ? 'go test' : 'go test -race', cmd: 'go', args: fast ? ['test', './...'] : ['test', '-race', '-count=1', './...'] },
  { name: 'contracts (JSON Schema)', cmd: 'node', args: ['scripts/validate-contracts.mjs'] },
  { name: 'tsc (all packages)', cmd: 'pnpm', args: ['-r', '--if-present', 'typecheck'] },
  { name: 'vitest (all packages)', cmd: 'pnpm', args: ['-r', '--if-present', 'test'] },
  {
    name: 'cargo clippy (apps/sahne)',
    cmd: 'cargo',
    args: ['clippy', '--all-targets', '--all-features', '--manifest-path', 'apps/sahne/src-tauri/Cargo.toml', '--', '-D', 'warnings'],
    skip: fast,
  },
]

let failed = 0
for (const step of steps) {
  if (step.skip) {
    console.log(`- ${step.name}: atlandı (--fast)`)
    continue
  }
  const started = Date.now()
  const r = spawnSync(step.cmd, step.args, {
    cwd: step.cwd ?? root,
    encoding: 'utf8',
    shell: process.platform === 'win32',
    maxBuffer: 64 * 1024 * 1024,
  })
  const secs = ((Date.now() - started) / 1000).toFixed(1)
  const out = `${r.stdout ?? ''}${r.stderr ?? ''}`.trim()
  const ok = r.status === 0 && (!step.emptyStdout || (r.stdout ?? '').trim() === '')
  if (ok) {
    console.log(`✓ ${step.name} (${secs}s)`)
  } else {
    failed++
    console.log(`✗ ${step.name} (${secs}s)`)
    if (r.error) console.log(`  ${r.error.message}`)
    if (out) console.log(out.split('\n').map((l) => `  ${l}`).join('\n'))
  }
}

if (!existsSync(join(root, 'apps/sahne/src-tauri/icons/icon.ico'))) {
  console.log('! apps/sahne/src-tauri/icons eksik: pnpm --filter @tahtapilot/sahne tauri icon ../../packages/assets/brand/png/app-icon-1024.png')
}

console.log(failed === 0 ? '\nHepsi geçti.' : `\n${failed} adım başarısız.`)
process.exit(failed === 0 ? 0 : 1)
