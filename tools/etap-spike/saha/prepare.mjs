// Developer-only preparation. The teacher receives the final deb, never this script.
import { mkdirSync, readFileSync, writeFileSync } from 'node:fs'
import { spawnSync } from 'node:child_process'
import { fileURLToPath } from 'node:url'
import { dirname, join, resolve } from 'node:path'
import { strings } from '../../../packages/theme/src/strings.ts'

const root = resolve(dirname(fileURLToPath(import.meta.url)), '../../..')
const mode = process.argv[2]
if (mode === 'helper') {
  const out = join(root, 'tools/etap-spike/dist/field-tests')
  mkdirSync(out, { recursive: true })
  const build = spawnSync('go', ['build', '-trimpath', '-ldflags=-s -w', '-o', join(out, 'tp-netprobe'), './cmd/tp-netprobe'], {
    cwd: root, env: { ...process.env, GOOS: 'linux', GOARCH: 'amd64', CGO_ENABLED: '0' }, stdio: 'inherit',
  })
  process.exitCode = build.status ?? 1
} else if (mode === 'config') {
  const crate = join(root, 'apps/sahne/src-tauri')
  const folder = join(crate, 'field-resources')
  mkdirSync(folder, { recursive: true })
  const base = JSON.parse(readFileSync(join(crate, 'tauri.conf.json'), 'utf8'))
  writeFileSync(join(folder, 'targets.json'), readFileSync(join(root, 'tools/etap-spike/saha/targets.json')))
  writeFileSync(join(folder, 'saha.desktop'), `[Desktop Entry]\nType=Application\nName=${strings.fieldTests.title}\nComment=${strings.fieldTests.intro}\nExec={{exec}}\nIcon={{icon}}\nTerminal=false\nCategories=Education;Utility;\n`)
  const config = {
    version: '0.0.3',
    app: { windows: [...base.app.windows, { label: 'field-tests', title: strings.fieldTests.title, url: 'index.html#field-tests', width: 1280, height: 900, minWidth: 800, minHeight: 600, maximized: true, visible: true, center: true }] },
    bundle: {
      resources: { 'field-resources/tp-netprobe': 'field-tests/tp-netprobe', 'field-resources/targets.json': 'field-tests/targets.json', 'field-resources/content': 'field-tests/content' },
      linux: { deb: { desktopTemplate: join(folder, 'saha.desktop') } },
    },
  }
  writeFileSync(join(folder, 'tauri.saha.json'), `${JSON.stringify(config, null, 2)}\n`)
} else {
  throw new Error('expected helper or config')
}
