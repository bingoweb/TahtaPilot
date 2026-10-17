import { createHash } from 'node:crypto'
import { spawnSync } from 'node:child_process'
import { mkdtempSync, readFileSync, readdirSync, rmSync } from 'node:fs'
import { createRequire } from 'node:module'
import { tmpdir } from 'node:os'
import { dirname, join, resolve } from 'node:path'
import { expect, it } from 'vitest'

it('excludes the spike from normal builds and embeds the matching worker and all local PDF resources in spike builds', () => {
  const require = createRequire(import.meta.url)
  const app = resolve(import.meta.dirname, '../..')
  const vite = join(dirname(require.resolve('vite/package.json')), 'bin/vite.js')
  const pdf = dirname(require.resolve('pdfjs-dist/package.json'))
  const temp = mkdtempSync(join(tmpdir(), 'tahtapilot-pdf-bundle-'))
  const hash = (path: string) => createHash('sha256').update(readFileSync(path)).digest('hex')
  try {
    for (const mode of ['normal', 'spike', 'field']) {
      const enabled = mode !== 'normal'
      const out = join(temp, mode)
      const build = spawnSync(process.execPath, [vite, 'build', '--outDir', out, '--emptyOutDir'], {
        cwd: app, env: { ...process.env, VITE_ETAP_SPIKE: enabled ? '1' : '0', VITE_FIELD_TESTS: mode === 'field' ? '1' : '0' }, encoding: 'utf8',
      })
      expect(build.status, `${build.stdout}\n${build.stderr}`).toBe(0)
      const files = readdirSync(out, { recursive: true }).map(String).map((file) => file.replaceAll('\\', '/'))
      expect(files.some((file) => /PdfSpike-.*\.js$/.test(file))).toBe(enabled)
      expect(files.some((file) => file.startsWith('pdf-spike/'))).toBe(enabled)
      expect(files.some((file) => /FieldCenter-.*\.js$/.test(file))).toBe(mode === 'field')
      if (!enabled) continue
      const worker = files.find((file) => /pdf\.worker\.min-.*\.mjs$/.test(file))
      expect(worker).toBeDefined()
      expect(hash(join(out, worker!))).toBe(hash(join(pdf, 'legacy/build/pdf.worker.min.mjs')))
      for (const folder of ['cmaps', 'standard_fonts', 'wasm', 'iccs']) {
        for (const file of readdirSync(join(pdf, folder))) expect(hash(join(out, 'pdf-spike', folder, file))).toBe(hash(join(pdf, folder, file)))
      }
      expect(hash(join(out, 'pdf-spike/LICENSE'))).toBe(hash(join(pdf, 'LICENSE')))
    }
  } finally { rmSync(temp, { recursive: true, force: true }) }
}, 30_000)
