// Validates contracts/fixtures against contracts/schema with a real JSON Schema
// engine (ajv, draft 2020-12). The Go and TS hand-written parsers are tested
// against the same fixtures; this script proves the fixtures match the schema.
import { readFileSync, readdirSync } from 'node:fs'
import { join } from 'node:path'
import Ajv2020 from 'ajv/dist/2020.js'

const root = join(import.meta.dirname, '..', 'contracts')
const load = (...p) => JSON.parse(readFileSync(join(root, ...p), 'utf8'))

const ajv = new Ajv2020({ strict: false, allErrors: true })
const state = load('schema', 'state.schema.json')
ajv.addSchema(state, 'state.schema.json')
ajv.addSchema(load('schema', 'intents.schema.json'))
const validate = ajv.compile(load('schema', 'envelope.schema.json'))

let bad = 0
for (const dir of ['valid', 'invalid']) {
  for (const f of readdirSync(join(root, 'fixtures', dir)).filter((x) => x.endsWith('.json'))) {
    const ok = validate(load('fixtures', dir, f))
    if (ok !== (dir === 'valid')) {
      bad++
      console.error(`${dir}/${f}: ${dir === 'valid' ? ajv.errorsText(validate.errors) : 'şema bunu kabul etti'}`)
    }
  }
}
if (bad) process.exit(1)
console.log('contracts: fixture\'lar şemayla uyumlu')
