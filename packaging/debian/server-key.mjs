// Build-time trust anchor preparation. No network or user-entered key fallback.
import { mkdirSync, readFileSync, writeFileSync } from 'node:fs'
import { dirname, join, resolve } from 'node:path'
import { fileURLToPath, pathToFileURL } from 'node:url'

const repository = resolve(dirname(fileURLToPath(import.meta.url)), '../..')

export function readPackagedServerKey(root = repository) {
  const file = join(root, 'packaging/server-pubkey.txt')
  const content = readFileSync(file, 'utf8')
  const lines = content.split(/\r?\n/).map((line) => line.trim()).filter((line) => line && !line.startsWith('#'))
  const key = lines[0] ?? ''
  const raw = Buffer.from(key, 'base64url')
  if (lines.length !== 1 || raw.length !== 32 || raw.toString('base64url') !== key) {
    throw new Error('packaging/server-pubkey.txt must contain exactly one canonical base64url 32-byte public key')
  }
  return { key, development: /GELİŞTİRME/u.test(content) }
}

export function prepareBoardEnvironment(output, root = repository) {
  const { key, development } = readPackagedServerKey(root)
  const template = readFileSync(join(root, 'packaging/debian/board.env.example'), 'utf8').replace(/\r\n/g, '\n')
  const slot = /^TP_SERVER_PUBKEY=.*$/gm
  if ([...template.matchAll(slot)].length !== 1) {
    throw new Error('board.env.example must have exactly one TP_SERVER_PUBKEY slot')
  }
  const warning = development ? '# GELİŞTİRME: Bu açık anahtar üretim sunucusuna ait değildir.\n' : ''
  const content = warning + template.replace(slot, `TP_SERVER_PUBKEY=${key}`)
  mkdirSync(dirname(output), { recursive: true })
  writeFileSync(output, content, { mode: 0o644 })
}

if (process.argv[1] && import.meta.url === pathToFileURL(resolve(process.argv[1])).href) {
  const args = process.argv.slice(2)
  if (args.length === 1 && args[0] === '--check') {
    const { development } = readPackagedServerKey()
    console.log(development ? 'Packaged server key validated (GELİŞTİRME).' : 'Packaged server key validated.')
  } else if (args.length === 1) {
    prepareBoardEnvironment(resolve(args[0]))
  } else {
    throw new Error('expected --check or the generated board.env path')
  }
}
