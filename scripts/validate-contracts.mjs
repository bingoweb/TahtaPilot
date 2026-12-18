// Validates contracts/fixtures against contracts/schema with a real JSON Schema
// engine (ajv, draft 2020-12). The Rust and TS hand-written parsers are tested
// against the same fixtures; this script proves the fixtures match the schema.
import { readFileSync, readdirSync } from 'node:fs'
import { join } from 'node:path'
import Ajv2020 from 'ajv/dist/2020.js'

const contracts = join(import.meta.dirname, '..', 'contracts')
const load = (...p) => JSON.parse(readFileSync(join(contracts, ...p), 'utf8'))

const base = 'https://tahtapilot.local/contracts/v2/'
const ajv = new Ajv2020({ strict: false, allErrors: true })
const intents = load('schema', 'v2', 'intents.schema.json')
ajv.addSchema(load('schema', 'v2', 'state.schema.json'))
ajv.addSchema(intents)
const envelope = ajv.compile(load('schema', 'envelope.schema.json'))
const argsOf = new Map(
  Object.keys(intents.properties).map((type) => [
    type,
    ajv.compile({ $ref: `${base}intents.schema.json#/properties/${type}` }),
  ]),
)

const checkEnvelope = (env) => (envelope(env) ? null : ajv.errorsText(envelope.errors))
// State model 2 (ADR 0020): intent args must also match the schema of their type.
const checkModel = (env) => {
  const error = checkEnvelope(env)
  if (error !== null || env.kind !== 'intent') return error
  const args = argsOf.get(env.type)
  if (!args) return `bilinmeyen niyet ${env.type}`
  return args(env.args) ? null : ajv.errorsText(args.errors)
}

let bad = 0
for (const [root, check] of [[[], checkEnvelope], [['v2'], checkModel]]) {
  for (const dir of ['valid', 'invalid']) {
    const path = ['fixtures', ...root, dir]
    for (const f of readdirSync(join(contracts, ...path)).filter((x) => x.endsWith('.json'))) {
      const error = check(load(...path, f))
      if ((error === null) !== (dir === 'valid')) {
        bad++
        console.error(`${[...root, dir, f].join('/')}: ${dir === 'valid' ? error : 'şema bunu kabul etti'}`)
      }
    }
  }
}
if (bad) process.exit(1)
console.log('contracts: fixture\'lar şemayla uyumlu')
