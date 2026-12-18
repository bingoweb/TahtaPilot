// Decides whether a push makes a release and writes that release's notes
// (user rule, 2026-12-18: every release tells in detail what is new).
//
//   node scripts/release-notes.mjs plan <before> <after> <file>
//   node scripts/release-notes.mjs render <version> <commit> <file>
//
// `plan` prints `publish=true|false` and keeps the notes in <file>; `render`
// prints the release text made of them. <before> is the commit of the newest
// release, so nothing that came since is left out, a refused push included.
// The notes are the files added to docs/surum-notlari/ since then (AGENTS.md
// §8). A product change without a note, or with one that says nothing, fails
// here; pushing the missing or corrected note is enough to make the release.
import { execFileSync } from 'node:child_process'
import { readFileSync, writeFileSync } from 'node:fs'
import { basename } from 'node:path'
import { pathToFileURL } from 'node:url'

export const NOTES = 'docs/surum-notlari/'
/** Shorter than this, a note cannot tell what was done. */
export const SHORTEST = 300

const NOT_PRODUCT = [/_test\.go$/, /\.test\.tsx?$/, /\.md$/, /^docs\//, /\/testdata\//, /^contracts\/fixtures\//]
const PRODUCT = [
  /^(apps|packages|internal|contracts|packaging|board|server|infra\/fly-edge)\//,
  /^cmd\/tahtapilot-server(-update)?\//,
  /^(go\.mod|go\.sum|package\.json|pnpm-lock\.yaml|pnpm-workspace\.yaml|tsconfig\.base\.json)$/,
]

/** Does this path reach the board, the server or the phone? */
export const isProduct = (path) => !NOT_PRODUCT.some((p) => p.test(path)) && PRODUCT.some((p) => p.test(path))

/** What is wrong with a note; empty when it is fine. */
export function problems(text) {
  const out = []
  const lines = text.trim().split('\n')
  if (!/^# \S/.test(lines[0])) out.push('ilk satır "# Başlık" olmalı')
  if (lines.filter((l) => l.startsWith('# ')).length > 1) out.push('tek bir "# " başlığı olmalı')
  if (!lines.some((l) => l.startsWith('- '))) out.push('yenilikler "- " ile tek tek yazılmalı')
  if (text.trim().length < SHORTEST) out.push(`not en az ${SHORTEST} harf olmalı, yapılan her şey anlatılmalı`)
  return out
}

/** The release text: which file to install, then every note in full. */
export function render(version, notes, commit) {
  const parts = notes.map((n) => n.trim().replaceAll(/^#/gm, '###'))
  return `${[
    `**Tahtaya kuracağın dosya:** \`tahtapilot_${version}_amd64.deb\``,
    'Tahtada yalnızca bu dosyayı indirip çift tıklaman yeterli; uygulama, arka plan hizmeti ve otomatik güncelleme bu tek pakette. Yanındaki iki küçük imza dosyası otomatik güncellemenin kendi dosyaları, onları indirmen gerekmiyor.',
    '## Bu sürümde',
    ...parts,
    `Kaynak: ${commit.slice(0, 7)}`,
  ].join('\n\n')}\n`
}

const git = (...args) => execFileSync('git', args, { encoding: 'utf8', maxBuffer: 64 * 1024 * 1024 })
const list = (...args) => git('-c', 'core.quotePath=false', ...args).split('\n').filter(Boolean)

function works(...args) {
  try {
    execFileSync('git', args, { stdio: 'ignore' })
    return true
  } catch {
    return false
  }
}

/** The notes since `before`, oldest first, or `null` when there is nothing to release. */
export function plan(before, after) {
  const known = works('cat-file', '-e', `${before}^{commit}`)
  // An old run started again: its commit is released already.
  if (known && works('merge-base', '--is-ancestor', after, before)) return null
  const changed = (...filter) =>
    known
      ? list('diff', '--name-only', ...filter, before, after)
      : list('diff-tree', '--root', '--no-commit-id', '--name-only', '-r', ...filter, after)
  const added = changed('--diff-filter=A', '--no-renames').filter((p) => p.startsWith(NOTES) && p.endsWith('.md'))
  if (added.length === 0) {
    if (!changed().some(isProduct)) return null
    throw new Error(`Ürün değişti ama ${NOTES} klasörüne sürüm notu eklenmedi.`)
  }
  const age = (path) => Number(git('log', '--diff-filter=A', '--format=%ct', '-1', after, '--', path))
  return added
    .map((path) => ({ path, age: age(path), text: git('show', `${after}:${path}`) }))
    .toSorted((a, b) => a.age - b.age || a.path.localeCompare(b.path, 'tr', { numeric: true }))
    .map(({ path, text }) => {
      const wrong = problems(text)
      if (wrong.length) throw new Error(`${basename(path)}: ${wrong.join('; ')}.`)
      return text
    })
}

function main([command, ...args]) {
  if (command === 'plan') {
    const [before, after, file] = args
    const notes = plan(before, after)
    if (notes) writeFileSync(file, JSON.stringify(notes))
    console.log(`publish=${notes !== null}`)
  } else if (command === 'render') {
    const [version, commit, file] = args
    process.stdout.write(render(version, JSON.parse(readFileSync(file, 'utf8')), commit))
  } else {
    throw new Error('usage: release-notes.mjs plan <before> <after> <file> | render <version> <commit> <file>')
  }
}

if (process.argv[1] && import.meta.url === pathToFileURL(process.argv[1]).href) {
  try {
    main(process.argv.slice(2))
  } catch (e) {
    console.error(`::error::${e.message}`)
    process.exit(1)
  }
}
