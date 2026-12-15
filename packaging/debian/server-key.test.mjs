import assert from 'node:assert/strict'
import { copyFileSync, mkdtempSync, mkdirSync, readFileSync, existsSync, realpathSync, rmSync, writeFileSync } from 'node:fs'
import { spawnSync } from 'node:child_process'
import { tmpdir } from 'node:os'
import { dirname, join } from 'node:path'
import { test } from 'node:test'
import { prepareBoardEnvironment } from './server-key.mjs'

const key = 'AAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAA'

function fixture(t, content) {
  const parent = realpathSync(tmpdir())
  const root = mkdtempSync(join(parent, 'tp-server-key-'))
  t.after(() => {
    const target = realpathSync(root)
    assert.equal(dirname(target), parent)
    assert.ok(target.startsWith(join(parent, 'tp-server-key-')))
    rmSync(target, { recursive: true, force: true })
  })
  mkdirSync(join(root, 'packaging/debian'), { recursive: true })
  writeFileSync(join(root, 'packaging/server-pubkey.txt'), content)
  writeFileSync(join(root, 'packaging/debian/board.env.example'), 'TP_BOARD_NAME=Board\nTP_SERVER_PUBKEY=\n')
  return { root, output: join(root, 'generated/board.env') }
}

test('embeds exactly the packaged public key and its development warning without user input', (t) => {
  const { root, output } = fixture(t, `# GELİŞTİRME anahtarı\n${key}\n`)
  prepareBoardEnvironment(output, root)
  const env = readFileSync(output, 'utf8')
  assert.equal(env.split('\n').filter((line) => line.startsWith('TP_SERVER_PUBKEY=')).length, 1)
  assert.ok(env.includes(`TP_SERVER_PUBKEY=${key}\n`))
  assert.ok(env.includes('GELİŞTİRME'))
  assert.ok(env.includes('TP_BOARD_NAME=Board\n'))
})

for (const content of ['', '# comment only\n', 'bad-key', `${key}=`, `${'A'.repeat(42)}B`, `${key}\n${key}\n`, Buffer.alloc(31).toString('base64url')]) {
  test(`rejects invalid packaged key: ${JSON.stringify(content)}`, (t) => {
    const { root, output } = fixture(t, content)
    assert.throws(() => prepareBoardEnvironment(output, root), /server-pubkey/)
    assert.equal(existsSync(output), false)
  })
}

test('a missing key file fails before generating configuration', (t) => {
  const { root, output } = fixture(t, key)
  rmSync(join(root, 'packaging/server-pubkey.txt'))
  assert.throws(() => prepareBoardEnvironment(output, root), /server-pubkey/)
  assert.equal(existsSync(output), false)
})

test('rejects duplicate key slots in the input template', (t) => {
  const { root, output } = fixture(t, key)
  writeFileSync(join(root, 'packaging/debian/board.env.example'), 'TP_SERVER_PUBKEY=\nTP_SERVER_PUBKEY=\n')
  assert.throws(() => prepareBoardEnvironment(output, root), /TP_SERVER_PUBKEY/)
  assert.equal(existsSync(output), false)
})

test('the actual package hook exits unsuccessfully when the key file is invalid', (t) => {
  const { root, output } = fixture(t, '')
  const cli = join(root, 'packaging/debian/server-key.mjs')
  copyFileSync(join(import.meta.dirname, 'server-key.mjs'), cli)
  const result = spawnSync(process.execPath, [cli, output], { encoding: 'utf8' })
  assert.notEqual(result.status, 0)
  assert.match(result.stderr, /server-pubkey/)
  assert.equal(existsSync(output), false)
})
