import { createHash } from 'node:crypto'
import { spawnSync } from 'node:child_process'
import { mkdirSync, readFileSync, readdirSync, writeFileSync } from 'node:fs'
import { join, resolve } from 'node:path'
import { expect, it } from 'vitest'

const root = resolve(import.meta.dirname, '../..')
const output = join(import.meta.dirname, 'dist', 'sahne')
const sha256 = (path: string) => createHash('sha256').update(readFileSync(path)).digest('hex')

it('builds an amd64 deb on Debian 12 and installs it with all libraries in a clean Debian 12 container', () => {
  const serverKey = readFileSync(join(root, 'packaging/server-pubkey.txt'), 'utf8').split(/\r?\n/).map((line) => line.trim()).find((line) => line && !line.startsWith('#'))
  expect(serverKey).toMatch(/^[A-Za-z0-9_-]{43}$/)
  mkdirSync(output, { recursive: true })
  const cargoLock = sha256(join(root, 'apps/sahne/src-tauri/Cargo.lock'))
  const pnpmLock = sha256(join(root, 'pnpm-lock.yaml'))
  const build = spawnSync('docker', [
    'run', '--rm', '--name', `tahtapilot-sahne-build-${process.pid}`,
    '--label', 'org.tahtapilot.step=0.5', '--platform', 'linux/amd64',
    '--mount', `type=bind,source=${root},target=/src,readonly`,
    '--mount', `type=bind,source=${output},target=/out`,
    '--mount', 'type=volume,source=tahtapilot-sahne-cache,target=/cache',
    'node:26.11.1-bookworm-slim', 'bash', '/src/tools/etap-spike/build-sahne.sh',
  ], { encoding: 'utf8', timeout: 1_800_000, maxBuffer: 32 * 1024 * 1024 })
  writeFileSync(join(output, 'build.log'), `${build.stdout ?? ''}\n${build.stderr ?? ''}`)
  expect(build.status, `${build.stdout ?? ''}\n${build.stderr ?? ''}`.slice(-12_000)).toBe(0)

  const packages = readdirSync(output).filter((file) => file.endsWith('.deb'))
  expect(packages).toHaveLength(1)
  const name = packages[0]!
  const deb = join(output, name)
  expect(readFileSync(deb).subarray(0, 8).toString('ascii')).toBe('!<arch>\n')
  expect(readFileSync(`${deb}.sha256`, 'utf8')).toBe(`${sha256(deb)}  ${name}\n`)

  const installScript = `
    export DEBIAN_FRONTEND=noninteractive
    apt-get update
    test "$(dpkg-deb -f "$1" Architecture)" = amd64
    tp_package=$(dpkg-deb -f "$1" Package)
    apt install --yes --no-install-recommends "$1"
    test "$(sed -n 's/^TP_SERVER_PUBKEY=//p' /etc/tahtapilot/board.env)" = "$2"
    test "$(dpkg-query -W -f='\${Status}' "$tp_package")" = 'install ok installed'
    test -x /usr/bin/tahtapilot-sahne
    ldd /usr/bin/tahtapilot-sahne | tee /tmp/sahne-ldd.txt
    ! grep -q 'not found' /tmp/sahne-ldd.txt
    printf 'CLEAN_DEBIAN_INSTALL_OK\\n'
  `
  const install = spawnSync('docker', [
    'run', '--rm', '--name', `tahtapilot-sahne-install-${process.pid}`,
    '--label', 'org.tahtapilot.step=0.5', '--platform', 'linux/amd64',
    '--mount', `type=bind,source=${output},target=/out,readonly`,
    'debian:12-slim', 'bash', '-euc', installScript, '_', `/out/${name}`, serverKey!,
  ], { encoding: 'utf8', timeout: 600_000, maxBuffer: 32 * 1024 * 1024 })
  writeFileSync(join(output, 'install.log'), `${install.stdout ?? ''}\n${install.stderr ?? ''}`)
  expect(install.status, `${install.stdout ?? ''}\n${install.stderr ?? ''}`.slice(-12_000)).toBe(0)
  expect(install.stdout).toContain('CLEAN_DEBIAN_INSTALL_OK')
  expect(sha256(join(root, 'apps/sahne/src-tauri/Cargo.lock'))).toBe(cargoLock)
  expect(sha256(join(root, 'pnpm-lock.yaml'))).toBe(pnpmLock)
}, 2_500_000)
