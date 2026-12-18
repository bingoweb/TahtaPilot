import assert from 'node:assert/strict'
import { execFileSync } from 'node:child_process'
import { mkdirSync, mkdtempSync, readFileSync, readdirSync, rmSync, writeFileSync } from 'node:fs'
import { tmpdir } from 'node:os'
import { dirname, join } from 'node:path'
import { test } from 'node:test'
import { NOTES, SHORTEST, isProduct, plan, problems, render } from './release-notes.mjs'

const note = (title) => `# ${title}\n\nNe değişti.\n\n- ${'Ayrıntılı anlatım. '.repeat(20)}\n`
const NONE = '0'.repeat(40)

/** A repository of its own; `commit(files)` returns the new commit. */
function repository(t) {
  const dir = mkdtempSync(join(tmpdir(), 'tp-notes-'))
  const home = process.cwd()
  const git = (...args) => execFileSync('git', args, { cwd: dir, encoding: 'utf8' }).trim()
  git('init', '-q')
  process.chdir(dir)
  t.after(() => {
    process.chdir(home)
    rmSync(dir, { recursive: true, force: true })
  })
  return (files) => {
    for (const [path, text] of Object.entries(files)) {
      mkdirSync(dirname(join(dir, path)), { recursive: true })
      writeFileSync(join(dir, path), text)
    }
    git('add', '-A')
    git('-c', 'user.name=t', '-c', 'user.email=t@example.org', '-c', 'commit.gpgsign=false', 'commit', '-q', '-m', 'x')
    return git('rev-parse', 'HEAD')
  }
}

test('only what reaches the board, the server or the phone is the product', () => {
  for (const p of ['board/tahtapilotd/src/main.rs', 'server/Cargo.lock', 'server/tahtapilot-server-update/src/main.rs', 'apps/kumanda/src/a.tsx']) {
    assert.equal(isProduct(p), true, p)
  }
  for (const p of ['docs/STATUS.md', 'server/tp-release/src/page.rs', 'server/tp-lab/Cargo.toml', 'scripts/check.mjs', 'apps/a.test.tsx', 'board/README.md', 'computer/tahta-ekran/src/main.rs']) {
    assert.equal(isProduct(p), false, p)
  }
})

test('a push without a product change makes no release', (t) => {
  const commit = repository(t)
  const a = commit({ 'docs/a.md': 'a' })
  assert.equal(plan(a, commit({ 'docs/b.md': 'b' })), null)
})

test('a product change without a note is refused, and the note alone is enough afterwards', (t) => {
  const commit = repository(t)
  const a = commit({ 'docs/a.md': 'a' })
  const b = commit({ 'server/a.rs': 'a' })
  assert.throws(() => plan(a, b), /sürüm notu eklenmedi/)
  const c = commit({ 'docs/surum-notlari/5.1.md': note('Bir') })
  assert.deepEqual(plan(b, c), [note('Bir')])
  // A later correction of the text is no release, and neither is an old run.
  assert.equal(plan(c, commit({ 'docs/surum-notlari/5.1.md': note('Düzeltilmiş') })), null)
  assert.equal(plan(c, c), null)
  assert.equal(plan(c, b), null)
})

test('what a refused push brought is released, and told, with the next one', (t) => {
  const commit = repository(t)
  const released = commit({ 'docs/a.md': 'a' })
  const refused = commit({ 'server/a.rs': 'a', 'docs/surum-notlari/5.1.md': '# Kısa\n\n- Düzeltme.\n' })
  assert.throws(() => plan(released, refused), /not en az/)
  const corrected = commit({ 'docs/surum-notlari/5.1.md': note('Bir') })
  assert.deepEqual(plan(released, corrected), [note('Bir')])
  const next = commit({ 'server/b.rs': 'b', 'docs/surum-notlari/5.2.md': note('İki') })
  assert.deepEqual(plan(released, next).toSorted(), [note('Bir'), note('İki')])
})

test('every note in the repository can be released', () => {
  const dir = join(import.meta.dirname, '..', NOTES)
  for (const name of readdirSync(dir)) {
    assert.deepEqual(problems(readFileSync(join(dir, name), 'utf8').replaceAll('\r\n', '\n')), [], name)
  }
})

test('a note that says nothing is refused', (t) => {
  assert.deepEqual(problems(note('Başlık')), [])
  assert.equal(problems('- Küçük düzeltmeler ve iyileştirmeler.').length, 2)
  assert.equal(problems(`# A\n\n${'x'.repeat(SHORTEST)}`).length, 1)
  assert.equal(problems(`${note('A')}${note('B')}`).length, 1)
  const commit = repository(t)
  const a = commit({ 'docs/a.md': 'a' })
  const b = commit({ 'server/a.rs': 'a', 'docs/surum-notlari/5.1.md': '# Kısa\n\n- Düzeltme.\n' })
  assert.throws(() => plan(a, b), /5\.1\.md: not en az/)
})

test('all notes of a push come in order, also when the commit before is unknown', (t) => {
  const commit = repository(t)
  const a = commit({ 'docs/surum-notlari/5.10.md': note('On'), 'docs/surum-notlari/5.9.md': note('Dokuz') })
  assert.deepEqual(plan(NONE, a), [note('Dokuz'), note('On')])
})

test('the release text carries the notes in full', () => {
  const text = render('0.370', [note('Bir'), note('İki')], 'abcdef0123')
  assert.match(text, /^\*\*Tahtaya kuracağın dosya:\*\* `tahtapilot_0\.370_amd64\.deb`\n/)
  assert.ok(text.includes('## Bu sürümde\n\n### Bir\n'))
  assert.ok(text.includes('\n### İki\n'))
  assert.ok(text.endsWith('\n\nKaynak: abcdef0\n'))
})
