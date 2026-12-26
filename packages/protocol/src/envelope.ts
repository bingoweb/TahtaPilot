// Mirrors contracts/schema/envelope.schema.json and board/crates/tp-protocol (Rust).
// Both implementations must accept contracts/fixtures/valid and reject
// contracts/fixtures/invalid. Never loosen this parser to make a fixture pass.

import type { BoardStateV2 } from './v2.ts'

export const PROTOCOL_VERSION = 1
export const MAX_ENVELOPE_BYTES = 8 * 1024

export type ErrorCode =
  | 'bad_request'
  | 'unknown_type'
  | 'bad_args'
  | 'forbidden'
  | 'invalid_state'
  | 'lease_invalid'
  | 'shell_offline'
  | 'rate_limited'
  | 'internal'

const ERROR_CODES: ReadonlySet<string> = new Set<ErrorCode>([
  'bad_request', 'unknown_type', 'bad_args', 'forbidden', 'invalid_state',
  'lease_invalid', 'shell_offline', 'rate_limited', 'internal',
])

export type PatchOp =
  | { op: 'add' | 'replace'; path: string; value: unknown }
  | { op: 'remove'; path: string }

export type IntentEnvelope = {
  v: 1
  kind: 'intent'
  id: string
  lease?: string
  baseRev: number
  type: string
  args: Record<string, unknown>
}

export type AckEnvelope =
  | { v: 1; kind: 'ack'; id: string; ok: true; rev: number; message?: string }
  | { v: 1; kind: 'ack'; id: string; ok: false; code: ErrorCode; message?: string; rev?: number }

export type StateEnvelope =
  | { v: 1; kind: 'state'; rev: number; snapshot: BoardStateV2 }
  | { v: 1; kind: 'state'; rev: number; patch: PatchOp[] }

export type SyncEnvelope = { v: 1; kind: 'sync' }
export type PointerEnvelope = { v: 1; kind: 'pointer'; x: number; y: number }

export type Envelope = IntentEnvelope | AckEnvelope | StateEnvelope | SyncEnvelope | PointerEnvelope

export type ParseResult = { ok: true; env: Envelope } | { ok: false; error: string }

const ID_RE = /^[A-Za-z0-9_-]{16,64}$/
const TYPE_RE = /^[a-z]+(\.[a-z]+)+$/
const PATH_RE = /^(\/[^/]+)+$/

const ALLOWED: Record<Envelope['kind'], ReadonlySet<string>> = {
  intent: new Set(['v', 'kind', 'id', 'lease', 'baseRev', 'type', 'args']),
  ack: new Set(['v', 'kind', 'id', 'ok', 'rev', 'code', 'message']),
  state: new Set(['v', 'kind', 'rev', 'snapshot', 'patch']),
  sync: new Set(['v', 'kind']),
  pointer: new Set(['v', 'kind', 'x', 'y']),
}

const isObject = (x: unknown): x is Record<string, unknown> =>
  typeof x === 'object' && x !== null && !Array.isArray(x)
const isRev = (x: unknown): x is number => Number.isInteger(x) && (x as number) >= 0
const fail = (error: string): ParseResult => ({ ok: false, error })

/** Parse a JSON string, enforcing the size limit first. */
export function parseEnvelopeText(text: string): ParseResult {
  if (new TextEncoder().encode(text).byteLength > MAX_ENVELOPE_BYTES) return fail('envelope too large')
  let raw: unknown
  try {
    raw = JSON.parse(text)
  } catch {
    return fail('invalid JSON')
  }
  return parseEnvelope(raw)
}

/** Structural validation of an already-parsed value. */
export function parseEnvelope(raw: unknown): ParseResult {
  if (!isObject(raw)) return fail('envelope must be an object')
  if (raw.v !== PROTOCOL_VERSION) return fail(`unsupported version ${String(raw.v)}`)
  const kind = raw.kind
  if (typeof kind !== 'string' || !Object.hasOwn(ALLOWED, kind)) return fail(`unknown kind ${String(kind)}`)
  const allowed = ALLOWED[kind as Envelope['kind']]
  for (const key of Object.keys(raw)) {
    if (!allowed.has(key)) return fail(`field ${key} not allowed for ${kind}`)
  }

  switch (kind) {
    case 'intent': {
      if (typeof raw.id !== 'string' || !ID_RE.test(raw.id)) return fail('intent id malformed')
      if (!isRev(raw.baseRev)) return fail('intent baseRev must be a non-negative integer')
      if (typeof raw.type !== 'string' || raw.type.length < 3 || raw.type.length > 64 || !TYPE_RE.test(raw.type)) {
        return fail('intent type malformed')
      }
      if (raw.lease !== undefined && (typeof raw.lease !== 'string' || raw.lease.length < 8 || raw.lease.length > 128)) {
        return fail('intent lease malformed')
      }
      if (!isObject(raw.args)) return fail('intent args must be an object')
      return { ok: true, env: raw as IntentEnvelope }
    }
    case 'ack': {
      if (typeof raw.id !== 'string' || !ID_RE.test(raw.id)) return fail('ack id malformed')
      if (typeof raw.ok !== 'boolean') return fail('ack ok required')
      if (raw.message !== undefined && (typeof raw.message !== 'string' || raw.message.length > 200)) {
        return fail('ack message malformed')
      }
      if (raw.ok) {
        if (!isRev(raw.rev)) return fail('positive ack requires rev')
        if (raw.code !== undefined) return fail('positive ack must not carry code')
      } else if (typeof raw.code !== 'string' || !ERROR_CODES.has(raw.code)) {
        return fail('negative ack requires a known code')
      }
      return { ok: true, env: raw as AckEnvelope }
    }
    case 'state': {
      if (!isRev(raw.rev)) return fail('state rev required')
      const hasSnap = 'snapshot' in raw
      const hasPatch = 'patch' in raw
      if (hasSnap === hasPatch) return fail('state must carry exactly one of snapshot or patch')
      if (hasSnap && !isObject(raw.snapshot)) return fail('snapshot must be an object')
      if (hasPatch) {
        if (!Array.isArray(raw.patch)) return fail('patch must be an array')
        for (const op of raw.patch) {
          if (!isObject(op) || !['add', 'replace', 'remove'].includes(op.op as string)) return fail('patch op invalid')
          if (typeof op.path !== 'string' || !PATH_RE.test(op.path)) return fail('patch path invalid')
        }
      }
      return { ok: true, env: raw as StateEnvelope }
    }
    case 'sync':
      return { ok: true, env: raw as SyncEnvelope }
    case 'pointer': {
      const inRange = (n: unknown) => typeof n === 'number' && n >= 0 && n <= 1
      if (!inRange(raw.x) || !inRange(raw.y)) return fail('pointer coordinates must be within [0,1]')
      return { ok: true, env: raw as PointerEnvelope }
    }
  }
  return fail('unreachable')
}
