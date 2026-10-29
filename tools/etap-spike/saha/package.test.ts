import { createHash } from 'node:crypto'
import { spawnSync } from 'node:child_process'
import { join, resolve } from 'node:path'
import { readFileSync, readdirSync, writeFileSync } from 'node:fs'
import { expect, it } from 'vitest'

const root = resolve(import.meta.dirname, '../../..')
const output = process.env.TP_FIELD_PACKAGE_DIR ?? join(root, 'tools/etap-spike/dist/field-app')
interface NativeReport {
  purpose: string
  tests: {
    system: { data: { os: string; arch: string; windowSnapshot: { windows: unknown[] }; content: { libreoffice: string | null; office: { file: string; state: string; pages: number }[]; media: { file: string; state: string }[] }; media: { mp4: string; webm: string; mp3: string } } }
    network: { state: string; data: { endpoints: unknown[] } }
    pdf: { data: { pages: number; samples: unknown[]; summary: { count: number; max: number; belowTarget: boolean }; sha256: string } }
    windows: { state: string }
  }
}

it('installs the single package, runs actual unprivileged X11/WebKit and saves one report without desktop configuration', () => {
  const serverKey = readFileSync(join(root, 'packaging/server-pubkey.txt'), 'utf8').split(/\r?\n/).map((line) => line.trim()).find((line) => line && !line.startsWith('#'))
  expect(serverKey).toMatch(/^[A-Za-z0-9_-]{43}$/)
  const packages = readdirSync(output).filter((file) => file.endsWith('_0.0.3_amd64.deb'))
  expect(packages).toHaveLength(1)
  const file = packages[0]!
  const hash = createHash('sha256').update(readFileSync(join(output, file))).digest('hex')
  expect(readFileSync(join(output, `${file}.sha256`), 'utf8')).toBe(`${hash}  ${file}\n`)
  const image = `tahtapilot-field-verify:${process.pid}`
  const build = spawnSync('docker', ['build', '-t', image, '-f', join(import.meta.dirname, 'verify.Dockerfile'), import.meta.dirname], { encoding: 'utf8', timeout: 600_000, maxBuffer: 16 * 1024 * 1024 })
  writeFileSync(join(output, 'verify-image.log'), `${build.stdout}\n${build.stderr}`)
  expect(build.status, `${build.stdout}\n${build.stderr}`.slice(-4000)).toBe(0)
  try {
    const script = `
      export DEBIAN_FRONTEND=noninteractive
      apt install --yes --no-install-recommends "$1"
      test "$(sed -n 's/^TP_SERVER_PUBKEY=//p' /etc/tahtapilot/board.env)" = "$2"
      ldd /usr/bin/tahtapilot-sahne > /out/ldd.log
      ! grep -q 'not found' /out/ldd.log
      tp_helper=$(find /usr/lib -path '*/field-tests/tp-netprobe' -type f)
      test -x "$tp_helper"
      "$tp_helper" -system -content "$(dirname "$tp_helper")/content" > /out/system-package-check.json
      grep -R -q 'Name=TahtaPilot Saha Testleri' /usr/share/applications
      test ! -f /home/fieldtester/.config/user-dirs.dirs
      test ! -d /home/fieldtester/Desktop
      timeout 600s runuser -u fieldtester -- env TP_FIELD_SELFTEST=1 XDG_SESSION_TYPE=x11 dbus-run-session -- xvfb-run -a -s '-screen 0 1920x1080x24 -nolisten tcp' /usr/bin/tahtapilot-sahne > /out/gui.log 2>&1
      test "$(find /home/fieldtester/Desktop/TahtaPilot-Saha-Raporlari -name '*.md' | wc -l)" = 1
      cp /home/fieldtester/Desktop/TahtaPilot-Saha-Raporlari/*.md /out/native-selftest.md
      printf 'NATIVE_FIELD_GUI_EMPTY_PROFILE_OK\\n'
    `
    const run = spawnSync('docker', ['run', '--rm', '--platform', 'linux/amd64', '--mount', `type=bind,source=${output},target=/out`, image, 'bash', '-euc', script, '_', `/out/${file}`, serverKey!], { encoding: 'utf8', timeout: 900_000, maxBuffer: 16 * 1024 * 1024 })
    writeFileSync(join(output, 'install-selftest.log'), `${run.stdout}\n${run.stderr}`)
    expect(run.status, `${run.stdout}\n${run.stderr}`.slice(-5000)).toBe(0)
    expect(run.stdout).toContain('NATIVE_FIELD_GUI_EMPTY_PROFILE_OK')
    const match = /```json\s*([\s\S]*?)\s*```/.exec(readFileSync(join(output, 'native-selftest.md'), 'utf8'))
    expect(match).not.toBeNull()
    const report = JSON.parse(match![1]!) as NativeReport
    expect(report.purpose).toBe('developer-selftest')
    expect(report.tests.system.data.os).toBe('linux')
    expect(report.tests.system.data.arch).toBe('amd64')
    expect(report.tests.system.data.windowSnapshot.windows).toHaveLength(3)
    expect(report.tests.system.data.content.office.map((item) => item.file)).toEqual(['ornek.docx', 'ornek.pptx'])
    expect(report.tests.system.data.content.media.map((item) => item.file)).toEqual(['ornek-h264.mp4', 'ornek-vp9.webm', 'ornek.mp3'])
    expect(report.tests.system.data.media).toMatchObject({ mp4: expect.any(String), webm: expect.any(String), mp3: expect.any(String) })
    expect(report.tests.network.state).not.toBe('running')
    expect(report.tests.network.data.endpoints.length).toBeGreaterThan(0)
    expect(report.tests.pdf.data.pages).toBe(20)
    expect(report.tests.pdf.data.samples).toHaveLength(19)
    expect(report.tests.pdf.data.summary.count).toBe(19)
    expect(report.tests.pdf.data.summary.belowTarget).toBe(report.tests.pdf.data.summary.max < 300)
    expect(report.tests.pdf.data.sha256).toMatch(/^[a-f0-9]{64}$/)
    expect(report.tests.windows.state).toBe('pending')
  } finally { spawnSync('docker', ['image', 'rm', image], { encoding: 'utf8' }) }
}, 1_520_000)
