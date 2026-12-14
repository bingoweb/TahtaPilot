// Stage side of the daemon link (docs/PROTOCOL.md §8). Rust relays raw NDJSON
// lines as strings; this module is the only place that reads or builds frames.
// Pure functions: StageWindow wires them to Tauri events.

import {
  LIMITS,
  MATERIAL_ID_PATTERN,
  MEDIA,
  PAIRING_ID_PATTERN,
  ZOOM_LEVELS,
  parseEnvelope,
  type AckEnvelope,
  type BoardState,
  type IntentEnvelope,
  type StateEnvelope,
} from '@tahtapilot/protocol'

export const EVT_IPC_IN = 'tp://ipc-in'
export const EVT_IPC_OUT = 'tp://ipc-out'
export const EVT_IPC_STATUS = 'tp://ipc-status'

/** The shell persists at most this often, and only after the revision changed. */
export const PERSIST_INTERVAL_MS = 5000
export const SHELL_VERSION: string = typeof __TP_VERSION__ === 'string' ? __TP_VERSION__ : '0.0.0-dev'

const releaseVersion = /^\d+\.\d{3}$/

// localStorage survives a Tauri restart; refuse restart if storage is unavailable.
export function shouldRestartShell(
  daemonVersion: string,
  shellVersion: string,
  storage: Pick<Storage, 'getItem' | 'setItem'>,
): boolean {
  if (!releaseVersion.test(daemonVersion) || !releaseVersion.test(shellVersion) || daemonVersion === shellVersion) return false
  try {
    if (storage.getItem('tp.restartedFor') === daemonVersion) return false
    storage.setItem('tp.restartedFor', daemonVersion)
    return true
  } catch {
    return false
  }
}

export type Inbound =
  | { t: 'welcome'; version: string; enrollment: 'unregistered' | 'registered'; snapshot: BoardState | null; paired: boolean | null; clockOffsetMs: number | null }
  | { t: 'clock'; offsetMs: number }
  | { t: 'invite'; url: string; expiresAt: number }
  | { t: 'invite-error' }
  | { t: 'forget-error' }
  | { t: 'selftest-stage' }
  | { t: 'sync' }
  | { t: 'intent'; origin: 'controller' | 'system'; env: IntentEnvelope }

type Obj = Record<string, unknown>
const isObj = (v: unknown): v is Obj => typeof v === 'object' && v !== null && !Array.isArray(v)
const isInt = (v: unknown, min: number, max = Number.MAX_SAFE_INTEGER): v is number =>
  Number.isSafeInteger(v) && (v as number) >= min && (v as number) <= max
const onlyKeys = (o: Obj, keys: string[]) => Object.keys(o).every((k) => keys.includes(k))

type ScreenSize = Pick<Screen, 'width' | 'height'> & { devicePixelRatio: number }

/** The lab's `info` shows the board's screen in device pixels and its scale, e.g. "1920x1080@1". */
export function helloFrame(screen?: ScreenSize): string {
  const dpr = screen?.devicePixelRatio ?? 0
  const width = Math.round((screen?.width ?? 0) * dpr)
  const height = Math.round((screen?.height ?? 0) * dpr)
  if (width > 0 && height > 0 && dpr > 0 && dpr <= 8) {
    return JSON.stringify({ t: 'hello', shellVersion: SHELL_VERSION, screen: `${width}x${height}@${Math.round(dpr * 100) / 100}` })
  }
  return JSON.stringify({ t: 'hello', shellVersion: SHELL_VERSION })
}

export function inviteRequestFrame(): string {
  return JSON.stringify({ t: 'invite-request' })
}

export function forgetDevicesFrame(): string {
  return JSON.stringify({ t: 'forget-devices' })
}

export function outFrame(env: AckEnvelope | StateEnvelope): string {
  return JSON.stringify({ t: 'out', env })
}

export function decisionFrame(pairingId: string, accept: boolean): string {
  return JSON.stringify({ t: 'decision', pairingId, accept })
}

export function releaseFrame(): string {
  return JSON.stringify({ t: 'release' })
}

export function persistFrame(state: BoardState): string {
  return JSON.stringify({ t: 'persist', snapshot: state })
}

/** Strict BoardState check (contracts/schema/state.schema.json) for a persisted snapshot. */
export function parseBoardState(raw: unknown): BoardState | null {
  if (!isObj(raw) || !onlyKeys(raw, ['rev', 'scene', 'overlays', 'controller', 'approval', 'incoming']) ||
    !('incoming' in raw) || !isInt(raw.rev, 0)) return null
  if (!validScene(raw.scene)) return null
  const overlays = raw.overlays
  if (!isObj(overlays) || !onlyKeys(overlays, ['timer', 'screen'])) return null
  const screen = overlays.screen
  if (screen !== undefined && screen !== null) {
    if (!isObj(screen)) return null
    if (screen.mode === 'blank') {
      if (!onlyKeys(screen, ['mode'])) return null
    } else if (screen.mode === 'freeze') {
      if (!onlyKeys(screen, ['mode', 'scene']) || !validScene(screen.scene)) return null
    } else return null
  }
  const timer = overlays.timer
  if (timer !== null) {
    if (!isObj(timer) || !isInt(timer.durationMs, LIMITS.timerMinMs, LIMITS.timerMaxMs)) return null
    if (timer.status === 'running') {
      if (!onlyKeys(timer, ['status', 'durationMs', 'endsAt']) || !isInt(timer.endsAt, 0)) return null
    } else if (timer.status === 'paused') {
      if (!onlyKeys(timer, ['status', 'durationMs', 'remainingMs']) || !isInt(timer.remainingMs, 0)) return null
    } else if (timer.status === 'done') {
      if (!onlyKeys(timer, ['status', 'durationMs'])) return null
    } else return null
  }
  const controller = raw.controller
  if (controller !== null) {
    if (!isObj(controller) || !onlyKeys(controller, ['name', 'since']) ||
      typeof controller.name !== 'string' || controller.name.length < 1 ||
      controller.name.length > LIMITS.controllerNameMax ||
      typeof controller.since !== 'string' || Number.isNaN(Date.parse(controller.since))) return null
  }
  const approval = raw.approval
  if (approval !== null) {
    if (!isObj(approval) || !onlyKeys(approval, ['pairingId', 'deviceName']) ||
      typeof approval.pairingId !== 'string' || !PAIRING_ID_PATTERN.test(approval.pairingId) ||
      typeof approval.deviceName !== 'string' || approval.deviceName.length < 1 ||
      approval.deviceName.length > LIMITS.deviceNameMax) return null
  }
  const incoming = raw.incoming
  if (incoming !== null) {
    if (!isObj(incoming) || typeof incoming.materialId !== 'string' ||
      !MATERIAL_ID_PATTERN.test(incoming.materialId)) return null
    if (incoming.status === 'failed') {
      if (!onlyKeys(incoming, ['materialId', 'status', 'reason']) ||
        !['download', 'checksum', 'convert', 'unsupported'].includes(incoming.reason as string)) return null
    } else if (incoming.status === 'downloading' || incoming.status === 'converting') {
      if (!onlyKeys(incoming, ['materialId', 'status'])) return null
    } else return null
  }
  return raw as BoardState
}

function validScene(scene: unknown): boolean {
  if (!isObj(scene)) return false
  if (scene.kind === 'idle') {
    if (!onlyKeys(scene, ['kind'])) return false
  } else if (scene.kind === 'attention') {
    if (!onlyKeys(scene, ['kind', 'message']) || typeof scene.message !== 'string' ||
      scene.message.length < 1 || scene.message.length > LIMITS.attentionMessageMax) return false
  } else if (scene.kind === 'content') {
    if (!onlyKeys(scene, ['kind', 'materialId', 'media', 'page', 'pageCount', 'zoom', 'playing']) ||
      typeof scene.materialId !== 'string' || !MATERIAL_ID_PATTERN.test(scene.materialId) ||
      !MEDIA.some((media) => media === scene.media) || !isInt(scene.page, 1) ||
      !isInt(scene.pageCount, 0, LIMITS.pageCountMax) || !ZOOM_LEVELS.some((level) => level === scene.zoom) ||
      typeof scene.playing !== 'boolean') return false
  } else return false
  return true
}

/** Parses one line from the daemon. Unknown or invalid frames return null. */
export function parseInbound(line: string): Inbound | null {
  let raw: unknown
  try {
    raw = JSON.parse(line)
  } catch {
    return null
  }
  if (!isObj(raw)) return null
  if (raw.t === 'welcome') {
    if (raw.enrollment !== 'unregistered' && raw.enrollment !== 'registered') return null
    if (typeof raw.version !== 'string') return null
    if (raw.paired !== undefined && typeof raw.paired !== 'boolean') return null
    if (raw.clockOffsetMs !== undefined && !Number.isSafeInteger(raw.clockOffsetMs)) return null
    const clockOffsetMs = typeof raw.clockOffsetMs === 'number' ? raw.clockOffsetMs : null
    const paired = typeof raw.paired === 'boolean' ? raw.paired : null
    if (raw.snapshot === undefined) return { t: 'welcome', version: raw.version, enrollment: raw.enrollment, snapshot: null, paired, clockOffsetMs }
    const snapshot = parseBoardState(raw.snapshot)
    return { t: 'welcome', version: raw.version, enrollment: raw.enrollment, snapshot, paired, clockOffsetMs }
  }
  if (raw.t === 'clock') {
    if (!onlyKeys(raw, ['t', 'clockOffsetMs']) || !Number.isSafeInteger(raw.clockOffsetMs)) return null
    return { t: 'clock', offsetMs: raw.clockOffsetMs as number }
  }
  if (raw.t === 'invite') {
    if (!onlyKeys(raw, ['t', 'url', 'expiresAt']) ||
      typeof raw.url !== 'string' || !isInt(raw.expiresAt, 0)) return null
    return { t: 'invite', url: raw.url, expiresAt: raw.expiresAt }
  }
  if (raw.t === 'invite-error') {
    return onlyKeys(raw, ['t']) ? { t: 'invite-error' } : null
  }
  if (raw.t === 'forget-error') {
    return onlyKeys(raw, ['t']) ? { t: 'forget-error' } : null
  }
  if (raw.t === 'selftest-stage') {
    return onlyKeys(raw, ['t']) ? { t: 'selftest-stage' } : null
  }
  if (raw.t === 'sync') {
    return onlyKeys(raw, ['t']) ? { t: 'sync' } : null
  }
  if (raw.t === 'intent') {
    if (raw.origin !== 'controller' && raw.origin !== 'system') return null
    const parsed = parseEnvelope(raw.env)
    if (!parsed.ok || parsed.env.kind !== 'intent') return null
    return { t: 'intent', origin: raw.origin, env: parsed.env }
  }
  return null
}
