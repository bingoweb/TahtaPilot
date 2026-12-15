// Removes embedded C2PA provenance manifests from image assets (D102, ADR 0015).
// Usage: node scripts/strip-c2pa.mjs            → every .svg/.png/.gif in the repository
//        node scripts/strip-c2pa.mjs <file>...  → only these files
// Pixels and vector paths are not touched; only the manifest bytes are removed.
import { readFileSync, readdirSync, statSync, writeFileSync } from 'node:fs'
import { join, relative, sep } from 'node:path'

const root = join(import.meta.dirname, '..')
const SKIP_DIRS = new Set(['node_modules', '.git', 'dist', 'target', 'gen', 'var', 'legacy'])
const PNG_SIG = Buffer.from([0x89, 0x50, 0x4e, 0x47, 0x0d, 0x0a, 0x1a, 0x0a])
const GIF_C2PA = Buffer.from([0x21, 0xff, 0x0b, ...Buffer.from('C2PA_GIF', 'latin1')])

function* walk(dir) {
  for (const name of readdirSync(dir)) {
    if (SKIP_DIRS.has(name)) continue
    const p = join(dir, name)
    if (statSync(p).isDirectory()) yield* walk(p)
    else yield p
  }
}

export function stripSvg(text) {
  const out = text
    .replaceAll(/<metadata>\s*<c2pa:manifest>[^<]*<\/c2pa:manifest>\s*<\/metadata>/g, '')
    .replaceAll(/\s+xmlns:c2pa="http:\/\/c2pa\.org\/manifest"/g, '')
  if (/c2pa/i.test(out)) throw new Error('SVG still contains c2pa')
  return out
}

export function stripPng(buf) {
  if (!buf.subarray(0, 8).equals(PNG_SIG)) throw new Error('not a PNG')
  const parts = [buf.subarray(0, 8)]
  let offset = 8
  while (offset < buf.length) {
    const end = offset + 12 + buf.readUInt32BE(offset)
    if (buf.toString('latin1', offset + 4, offset + 8) !== 'caBX') parts.push(buf.subarray(offset, end))
    offset = end
  }
  return Buffer.concat(parts)
}

export function stripGif(buf) {
  const start = buf.indexOf(GIF_C2PA)
  if (start < 0) return buf
  if (buf.indexOf(GIF_C2PA, start + 1) >= 0) throw new Error('more than one C2PA_GIF block')
  let offset = start + 14
  while (buf[offset] !== 0) offset += buf[offset] + 1
  return Buffer.concat([buf.subarray(0, start), buf.subarray(offset + 1)])
}

const args = process.argv.slice(2)
const targets = args.length ? args.map((f) => join(root, f)) : [...walk(root)].filter((p) => /\.(svg|png|gif)$/i.test(p))
let changed = 0
for (const path of targets) {
  const buf = readFileSync(path)
  if (!buf.toString('latin1').toLowerCase().includes('c2pa')) continue
  const out = /\.svg$/i.test(path) ? Buffer.from(stripSvg(buf.toString('utf8')), 'utf8')
    : /\.png$/i.test(path) ? stripPng(buf)
    : /\.gif$/i.test(path) ? stripGif(buf)
    : null
  if (out === null) throw new Error(`unsupported file: ${path}`)
  if (out.toString('latin1').toLowerCase().includes('c2pa')) throw new Error(`c2pa left in ${path}`)
  writeFileSync(path, out)
  changed++
  console.log(`${relative(root, path).split(sep).join('/')}: ${buf.length} -> ${out.length}`)
}
console.log(`strip-c2pa: ${changed} dosya temizlendi`)
