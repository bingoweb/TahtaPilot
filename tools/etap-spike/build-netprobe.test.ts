import { createHash } from 'node:crypto'
import { spawnSync } from 'node:child_process'
import { copyFileSync, mkdirSync, mkdtempSync, readFileSync, rmSync, writeFileSync } from 'node:fs'
import { tmpdir } from 'node:os'
import { join } from 'node:path'
import { expect, it } from 'vitest'

const script = join(import.meta.dirname, 'build-netprobe.mjs')
const dist = join(import.meta.dirname, 'dist')

it('builds a CGO-free Linux amd64 binary from outside the repository and hashes it', () => {
  const cwd = mkdtempSync(join(tmpdir(), 'tahtapilot-netprobe-'))
  try {
    const build = spawnSync(process.execPath, [script], {
      cwd,
      env: { ...process.env, GOOS: 'windows', GOARCH: '386', CGO_ENABLED: '1' },
      encoding: 'utf8',
      timeout: 120_000,
    })
    expect(build.status, `${build.stdout}\n${build.stderr}`).toBe(0)

    const binary = join(dist, 'tp-netprobe')
    const bytes = readFileSync(binary)
    expect([...bytes.subarray(0, 6)]).toEqual([0x7f, 0x45, 0x4c, 0x46, 2, 1])
    expect(bytes.readUInt16LE(18)).toBe(62)

    const info = spawnSync('go', ['version', '-m', binary], { encoding: 'utf8' })
    expect(info.status, info.stderr).toBe(0)
    expect(info.stdout).toContain('GOOS=linux')
    expect(info.stdout).toContain('GOARCH=amd64')
    expect(info.stdout).toContain('CGO_ENABLED=0')

    const hash = createHash('sha256').update(bytes).digest('hex')
    expect(readFileSync(join(dist, 'tp-netprobe.sha256'), 'utf8')).toBe(`${hash}  tp-netprobe\n`)
  } finally {
    rmSync(cwd, { recursive: true, force: true })
  }
}, 130_000)

it('rejects a failed Go build without refreshing the checksum of a stale binary', () => {
  const root = mkdtempSync(join(tmpdir(), 'tahtapilot-netprobe-failure-'))
  try {
    const tool = join(root, 'tools', 'etap-spike')
    const output = join(tool, 'dist')
    mkdirSync(output, { recursive: true })
    copyFileSync(script, join(tool, 'build-netprobe.mjs'))
    writeFileSync(join(tool, 'NETPROBE-KART.md'), '# Test card\n')
    writeFileSync(join(output, 'tp-netprobe'), 'previous binary')
    writeFileSync(join(output, 'tp-netprobe.sha256'), 'previous checksum\n')

    const build = spawnSync(process.execPath, [join(tool, 'build-netprobe.mjs')], {
      cwd: root,
      env: { ...process.env, GOWORK: 'off' },
      encoding: 'utf8',
      timeout: 30_000,
    })
    expect(build.error).toBeUndefined()
    expect(build.status).toBe(1)
    expect(readFileSync(join(output, 'tp-netprobe.sha256'), 'utf8')).toBe('previous checksum\n')
  } finally {
    rmSync(root, { recursive: true, force: true })
  }
})
