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

// State model 2 (ADR 0020): the same envelope, whose snapshot is the v2 state
// and whose intent args must match the v2 schema for their type.
const v2 = new Ajv2020({ strict: false, allErrors: true })
const v2Base = 'https://tahtapilot.local/contracts/v2/'
v2.addSchema(load('schema', 'v2', 'state.schema.json'))
const intentsV2 = load('schema', 'v2', 'intents.schema.json')
v2.addSchema(intentsV2)
const validateV2 = v2.compile({ ...load('schema', 'envelope.schema.json'), $id: `${v2Base}envelope.schema.json` })
const argsV2 = new Map(
  Object.keys(intentsV2.properties).map((type) => [
    type,
    v2.compile({ $ref: `${v2Base}intents.schema.json#/properties/${type}` }),
  ]),
)
const checkV2 = (env) => {
  if (!validateV2(env)) return v2.errorsText(validateV2.errors)
  if (env.kind !== 'intent') return null
  const args = argsV2.get(env.type)
  if (!args) return `bilinmeyen niyet ${env.type}`
  return args(env.args) ? null : v2.errorsText(args.errors)
}
for (const dir of ['valid', 'invalid']) {
  for (const f of readdirSync(join(root, 'fixtures', 'v2', dir)).filter((x) => x.endsWith('.json'))) {
    const error = checkV2(load('fixtures', 'v2', dir, f))
    if ((error === null) !== (dir === 'valid')) {
      bad++
      console.error(`v2/${dir}/${f}: ${dir === 'valid' ? error : 'şema bunu kabul etti'}`)
    }
  }
}
if (bad) process.exit(1)
console.log('contracts: fixture\'lar şemayla uyumlu')
