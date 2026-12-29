import { readdirSync, readFileSync } from 'node:fs'
import { join } from 'node:path'

const root = join(import.meta.dirname, '..', '..', '..', '..', 'contracts', 'fixtures')

/** The messages in one folder of contracts/fixtures, each with its file name. */
export function load(dir: 'valid' | 'invalid' | 'v2/valid' | 'v2/invalid') {
  const files = readdirSync(join(root, dir)).filter((f) => f.endsWith('.json'))
  if (files.length === 0) throw Error(`no messages in ${dir}`)
  return files.map((f) => [f, readFileSync(join(root, dir, f), 'utf8')] as const)
}
