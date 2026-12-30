// State model 2 (ADR 0020): mirrors contracts/schema/v2 and
// board/crates/tp-protocol/src/v2.rs. Both must accept contracts/fixtures/v2/valid
// and reject contracts/fixtures/v2/invalid. The envelope is unchanged (envelope.ts).

import { MATERIAL_EXTENSIONS, MATERIAL_ID_PATTERN } from './materials.ts'

export const STATE_MODEL = 2
const MAX_WINDOWS = 30
export const MAX_SET_VOLUME = 100
/** `screen.tap` counts a place in this many steps along each side of the screen (ADR 0062). */
export const TAP_STEPS = 10_000
const MAX_STATE_VOLUME = 150
const MAX_URL_CHARS = 2048
export const MAX_MATERIAL_BYTES = 94_371_840

export const PROGRAM_KINDS = ['pdf', 'slides', 'document', 'sheet', 'image', 'media', 'browser', 'other'] as const
export type ProgramKind = (typeof PROGRAM_KINDS)[number]

export const ACTIONS = [
  'next', 'prev', 'first', 'last', 'zoomIn', 'zoomOut', 'zoomFit', 'fullscreen',
  'play', 'pause', 'toggle', 'seekBack', 'seekForward', 'close',
] as const
export type Action = (typeof ACTIONS)[number]

/** Programs `app.launch` may start (.desktop id without the suffix). */
export const LAUNCHABLE_APPS = [
  'onlyoffice-desktopeditors', 'libreoffice-writer', 'libreoffice-calc', 'libreoffice-impress',
  'org.gnome.Evince', 'google-chrome', 'firefox-esr', 'com.github.xournalpp.xournalpp',
  'com.github.maoschanz.drawing', 'tr.org.pardus.pen', 'tr.org.pardus.eta-screen-cover',
  'tr.org.pardus.eta.count', 'eta-keyboard', 'org.gnome.Calculator', 'google-earth-pro',
  'nemo', 'vlc', 'e-tahta', 'mikroskop-tahta', 'okuyorum',
] as const
export type LaunchableApp = (typeof LAUNCHABLE_APPS)[number]

type Empty = Record<string, never>

export type IntentArgsV2 = {
  'file.open': { materialId: string }
  'link.open': { url: string }
  'program.act': { action: Action }
  'window.focus': { id: string }
  'window.minimize': { id: string }
  'window.close': { id: string }
  'desktop.show': Empty
  'audio.set': { volume: number; muted?: boolean } | { volume?: number; muted: boolean }
  'screen.lock': Empty
  'app.launch': { app: LaunchableApp }
  'power.off': Empty
  'power.reboot': Empty
  'power.cancel': Empty
  'screen.view': { live: boolean }
  /** One click, in steps of `TAP_STEPS` from the top left corner. */
  'screen.tap': { x: number; y: number }
  'lease.end': Empty
  'system.controller': { name: string; since: string } | { name: null }
  /** `open: false`: the file is kept for later and does not open by itself. */
  'system.incoming': { materialId: string; ext: string; size: number; sha256: string; open?: boolean }
  'system.stream': { materialId: string; ext: string; size: number; sha256: string; durationMs?: number; open?: boolean }
  'system.film': { materialId: string; size: number; durationMs: number; open?: boolean }
  'system.filmed': { materialId: string; size: number; sha256: string; open?: boolean }
  'system.approval':
    | { pairingId: string; deviceName: string; code: string }
    | { pairingId: string; outcome: 'approved' | 'rejected' }
}
export type IntentTypeV2 = keyof IntentArgsV2

/** One day. */
const MAX_DURATION_MS = 86_400_000

/** The largest film the phone may make while it sends it: 1 GiB (ADR 0058). */
export const MAX_FILM_BYTES = 1_073_741_824

type SystemIntentV2 = Extract<IntentTypeV2, `system.${string}`>
const SYSTEM_INTENTS_V2 = [
  'system.controller', 'system.incoming', 'system.stream', 'system.film', 'system.filmed', 'system.approval',
] as const satisfies readonly SystemIntentV2[]
/** Intents only the server sends; the phone never does. */
export const SYSTEM_ONLY_V2: ReadonlySet<string> = new Set(SYSTEM_INTENTS_V2)

/** Every intent a phone (or the lab) may send to a model-2 board. */
export const PHONE_INTENTS_V2 = [
  'file.open', 'link.open', 'program.act', 'window.focus', 'window.minimize', 'window.close',
  'desktop.show', 'audio.set', 'screen.lock', 'app.launch', 'power.off', 'power.reboot',
  'power.cancel', 'screen.view', 'screen.tap', 'lease.end',
] as const satisfies readonly Exclude<IntentTypeV2, SystemIntentV2>[]
export type PhoneIntentV2 = (typeof PHONE_INTENTS_V2)[number]

export type ControllerV2 = { name: string; since: string }
export type IncomingStateV2 =
  | { materialId: string; status: 'downloading' }
  | { materialId: string; status: 'failed'; reason: 'download' | 'checksum' | 'unsupported' | 'open' }
export type WindowInfo = { id: string; kind: ProgramKind; app: string; minimized: boolean }

/** Never holds window titles, file names or paths. */
export type BoardStateV2 = {
  model: 2
  rev: number
  controller: ControllerV2 | null
  incoming: IncomingStateV2 | null
  open: { materialId: string; kind: ProgramKind } | null
  focus: { window: string; kind: ProgramKind; fullscreen: boolean } | null
  windows: WindowInfo[]
  media: { status: 'playing' | 'paused' | 'stopped'; positionMs?: number; lengthMs?: number } | null
  audio: { volume: number; muted: boolean } | null
  screen: { seq: number; at: number; live: boolean } | null
  power: {
    canPowerOff: boolean
    canReboot: boolean
    pending: { action: 'off' | 'reboot'; at: number } | null
  }
}

export type Check<T> = { ok: true; value: T } | { ok: false; error: string }

const WINDOW_ID = /^[0-9a-f]{1,8}$/
const APP_NAME = /^[A-Za-z0-9._-]{1,64}$/
const SHA256 = /^[0-9a-f]{64}$/
const CODE = /^[0-9]{4}$/
const URL_SCHEME = /^[Hh][Tt][Tt][Pp][Ss]?:\/\//
const EXTENSIONS: ReadonlySet<string> = new Set(Object.values(MATERIAL_EXTENSIONS).flat())

class Bad extends Error {}
const bad = (what: string): never => {
  throw new Bad(what)
}
const isObject = (x: unknown): x is Record<string, unknown> =>
  typeof x === 'object' && x !== null && !Array.isArray(x)
const chars = (s: string) => [...s].length

/** Exactly these keys (`optional` ones may be missing). */
function keys(o: unknown, required: readonly string[], optional: readonly string[] = []): Record<string, unknown> {
  if (!isObject(o)) return bad('not an object')
  for (const k of Object.keys(o)) if (!required.includes(k) && !optional.includes(k)) bad(`unknown field ${k}`)
  for (const k of required) if (!(k in o)) bad(`missing ${k}`)
  return o
}
const str = (v: unknown, what: string): string => (typeof v === 'string' ? v : bad(what))
const bool = (v: unknown, what: string): boolean => (typeof v === 'boolean' ? v : bad(what))
const int = (v: unknown, min: number, max: number, what: string): number =>
  Number.isInteger(v) && (v as number) >= min && (v as number) <= max ? (v as number) : bad(what)
/** Whether a file opens by itself; it does when nothing is said. */
const opens = (o: Record<string, unknown>) => { if ('open' in o) bool(o.open, 'open') }
const oneOf = <T extends string>(list: readonly T[], v: unknown, what: string): T =>
  list.includes(v as T) ? (v as T) : bad(what)
const matches = (re: RegExp, v: unknown, what: string): string => (re.test(str(v, what)) ? (v as string) : bad(what))
const name = (v: unknown, what: string) => {
  const s = str(v, what)
  return chars(s) >= 1 && chars(s) <= 40 ? s : bad(what)
}
// Like Rust: at most 64 bytes (an RFC 3339 time is ASCII); the schema's
// date-time format itself is not checked by the contract check.
const since = (v: unknown) => {
  const s = str(v, 'since')
  const n = new TextEncoder().encode(s).length
  return n >= 1 && n <= 64 ? s : bad('since')
}

function intentArgs(type: string, a: unknown): void {
  switch (type) {
    case 'file.open':
      matches(MATERIAL_ID_PATTERN, keys(a, ['materialId']).materialId, 'materialId')
      return
    case 'link.open': {
      const url = str(keys(a, ['url']).url, 'url')
      if (!URL_SCHEME.test(url) || chars(url) > MAX_URL_CHARS) bad('url')
      return
    }
    case 'program.act':
      oneOf(ACTIONS, keys(a, ['action']).action, 'action')
      return
    case 'window.focus':
    case 'window.minimize':
    case 'window.close':
      matches(WINDOW_ID, keys(a, ['id']).id, 'id')
      return
    case 'audio.set': {
      const o = keys(a, [], ['volume', 'muted'])
      if (!('volume' in o) && !('muted' in o)) bad('volume or muted required')
      if ('volume' in o) int(o.volume, 0, MAX_SET_VOLUME, 'volume')
      if ('muted' in o) bool(o.muted, 'muted')
      return
    }
    case 'app.launch':
      oneOf(LAUNCHABLE_APPS, keys(a, ['app']).app, 'app')
      return
    case 'screen.view':
      bool(keys(a, ['live']).live, 'live')
      return
    case 'screen.tap': {
      const o = keys(a, ['x', 'y'])
      int(o.x, 0, TAP_STEPS - 1, 'x')
      int(o.y, 0, TAP_STEPS - 1, 'y')
      return
    }
    case 'desktop.show':
    case 'screen.lock':
    case 'power.off':
    case 'power.reboot':
    case 'power.cancel':
    case 'lease.end':
      keys(a, [])
      return
    case 'system.controller': {
      if (isObject(a) && a.name === null) return void keys(a, ['name'])
      const o = keys(a, ['name', 'since'])
      name(o.name, 'name')
      since(o.since)
      return
    }
    case 'system.incoming':
    case 'system.stream': {
      const timed = type === 'system.stream' && isObject(a) && 'durationMs' in a
      const o = keys(a, ['materialId', 'ext', 'size', 'sha256', ...(timed ? ['durationMs'] : [])], ['open'])
      opens(o)
      if (timed) int(o.durationMs, 1, MAX_DURATION_MS, 'durationMs')
      matches(MATERIAL_ID_PATTERN, o.materialId, 'materialId')
      if (!EXTENSIONS.has(str(o.ext, 'ext'))) bad('ext')
      int(o.size, 1, MAX_MATERIAL_BYTES, 'size')
      matches(SHA256, o.sha256, 'sha256')
      return
    }
    case 'system.film': {
      const o = keys(a, ['materialId', 'size', 'durationMs'], ['open'])
      opens(o)
      matches(MATERIAL_ID_PATTERN, o.materialId, 'materialId')
      int(o.size, 1, MAX_FILM_BYTES, 'size')
      int(o.durationMs, 1, MAX_DURATION_MS, 'durationMs')
      return
    }
    case 'system.filmed': {
      const o = keys(a, ['materialId', 'size', 'sha256'], ['open'])
      opens(o)
      matches(MATERIAL_ID_PATTERN, o.materialId, 'materialId')
      int(o.size, 1, MAX_FILM_BYTES, 'size')
      matches(SHA256, o.sha256, 'sha256')
      return
    }
    case 'system.approval': {
      if (isObject(a) && 'outcome' in a) {
        const c = keys(a, ['pairingId', 'outcome'])
        matches(MATERIAL_ID_PATTERN, c.pairingId, 'pairingId')
        oneOf(['approved', 'rejected'] as const, c.outcome, 'outcome')
        return
      }
      const o = keys(a, ['pairingId', 'deviceName', 'code'])
      matches(MATERIAL_ID_PATTERN, o.pairingId, 'pairingId')
      name(o.deviceName, 'deviceName')
      matches(CODE, o.code, 'code')
      return
    }
    default:
      bad(`unknown intent type ${type}`)
  }
}

/** Checks intent args against the model-2 schema for their type. */
export function checkIntentV2<T extends IntentTypeV2>(type: T, args: unknown): Check<IntentArgsV2[T]>
export function checkIntentV2(type: string, args: unknown): Check<unknown>
export function checkIntentV2(type: string, args: unknown): Check<unknown> {
  try {
    intentArgs(type, args)
    return { ok: true, value: args }
  } catch (e) {
    if (e instanceof Bad) return { ok: false, error: e.message }
    throw e
  }
}

const nullable = <T>(v: unknown, read: (v: unknown) => T): T | null => (v === null ? null : read(v))
const materialId = (v: unknown) => matches(MATERIAL_ID_PATTERN, v, 'materialId')
const epochMs = (v: unknown, what: string) => int(v, 0, Number.MAX_SAFE_INTEGER, what)

function state(s: unknown): void {
  const o = keys(s, ['model', 'rev', 'controller', 'incoming', 'open', 'focus', 'windows', 'media', 'audio', 'screen', 'power'])
  if (o.model !== STATE_MODEL) bad('model must be 2')
  epochMs(o.rev, 'rev')
  nullable(o.controller, (c) => {
    const x = keys(c, ['name', 'since'])
    name(x.name, 'controller.name')
    since(x.since)
  })
  nullable(o.incoming, (i) => {
    if (isObject(i) && i.status === 'downloading') return materialId(keys(i, ['materialId', 'status']).materialId)
    const x = keys(i, ['materialId', 'status', 'reason'])
    materialId(x.materialId)
    if (x.status !== 'failed') bad('incoming.status')
    oneOf(['download', 'checksum', 'unsupported', 'open'] as const, x.reason, 'incoming.reason')
  })
  nullable(o.open, (f) => {
    const x = keys(f, ['materialId', 'kind'])
    materialId(x.materialId)
    oneOf(PROGRAM_KINDS, x.kind, 'open.kind')
  })
  nullable(o.focus, (f) => {
    const x = keys(f, ['window', 'kind', 'fullscreen'])
    matches(WINDOW_ID, x.window, 'focus.window')
    oneOf(PROGRAM_KINDS, x.kind, 'focus.kind')
    bool(x.fullscreen, 'focus.fullscreen')
  })
  if (!Array.isArray(o.windows) || o.windows.length > MAX_WINDOWS) bad('windows')
  for (const w of o.windows as unknown[]) {
    const x = keys(w, ['id', 'kind', 'app', 'minimized'])
    matches(WINDOW_ID, x.id, 'window.id')
    oneOf(PROGRAM_KINDS, x.kind, 'window.kind')
    matches(APP_NAME, x.app, 'window.app')
    bool(x.minimized, 'window.minimized')
  }
  nullable(o.media, (m) => {
    const x = keys(m, ['status'], ['positionMs', 'lengthMs'])
    oneOf(['playing', 'paused', 'stopped'] as const, x.status, 'media.status')
    if ('positionMs' in x) epochMs(x.positionMs, 'media.positionMs')
    if ('lengthMs' in x) epochMs(x.lengthMs, 'media.lengthMs')
  })
  nullable(o.audio, (a) => {
    const x = keys(a, ['volume', 'muted'])
    int(x.volume, 0, MAX_STATE_VOLUME, 'audio.volume')
    bool(x.muted, 'audio.muted')
  })
  nullable(o.screen, (sc) => {
    const x = keys(sc, ['seq', 'at', 'live'])
    int(x.seq, 1, Number.MAX_SAFE_INTEGER, 'screen.seq')
    epochMs(x.at, 'screen.at')
    bool(x.live, 'screen.live')
  })
  const p = keys(o.power, ['canPowerOff', 'canReboot', 'pending'])
  bool(p.canPowerOff, 'power.canPowerOff')
  bool(p.canReboot, 'power.canReboot')
  nullable(p.pending, (x) => {
    const y = keys(x, ['action', 'at'])
    oneOf(['off', 'reboot'] as const, y.action, 'power.pending.action')
    epochMs(y.at, 'power.pending.at')
  })
}

/** Checks a model-2 snapshot; the phone shows nothing it did not check. */
export function checkStateV2(snapshot: unknown): Check<BoardStateV2> {
  try {
    state(snapshot)
    return { ok: true, value: snapshot as BoardStateV2 }
  } catch (e) {
    if (e instanceof Bad) return { ok: false, error: e.message }
    throw e
  }
}
