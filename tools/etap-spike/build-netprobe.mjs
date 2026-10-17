// Run with Node from any working directory; Go must be on the user's PATH.
import { spawnSync } from 'node:child_process'
import { createHash } from 'node:crypto'
import { copyFileSync, mkdirSync, readFileSync, writeFileSync } from 'node:fs'
import { join, resolve } from 'node:path'

const root = resolve(import.meta.dirname, '../..')
const dist = join(import.meta.dirname, 'dist')
const binary = join(dist, 'tp-netprobe')
mkdirSync(dist, { recursive: true })

const build = spawnSync('go', ['build', '-trimpath', '-o', binary, './cmd/tp-netprobe'], {
  cwd: root,
  env: { ...process.env, GOOS: 'linux', GOARCH: 'amd64', CGO_ENABLED: '0' },
  stdio: 'inherit',
})
if (build.error) {
  console.error(build.error.message)
  process.exit(1)
}
if (build.status !== 0) process.exit(build.status ?? 1)

const hash = createHash('sha256').update(readFileSync(binary)).digest('hex')
writeFileSync(join(dist, 'tp-netprobe.sha256'), `${hash}  tp-netprobe\n`)
copyFileSync(join(import.meta.dirname, 'NETPROBE-KART.md'), join(dist, 'NETPROBE-KART.md'))
console.log(`Built linux/amd64 field kit: ${dist}`)
