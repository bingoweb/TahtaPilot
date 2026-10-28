// Mirrors contracts/schema/intents.schema.json.
// Adding a type: docs/CONVENTIONS.md "Sözleşme değişikliği sırası".

export type IntentArgs = {
  'scene.idle': Record<string, never>
  'attention.show': { message?: string }
  'attention.hide': Record<string, never>
  'timer.start': { durationMs: number }
  'timer.pause': Record<string, never>
  'timer.resume': Record<string, never>
  'timer.clear': Record<string, never>
  'timer.adjust': { deltaMs: number }
  'lease.end': Record<string, never>
  'approval.decide': { pairingId: string; accept: boolean }
  'system.controller': { name: string; since: string } | { name: null }
  'system.approval': { pairingId: string; deviceName: string } | { pairingId: null }
}

export type IntentType = keyof IntentArgs

export const INTENT_TYPES = [
  'scene.idle',
  'attention.show',
  'attention.hide',
  'timer.start',
  'timer.pause',
  'timer.resume',
  'timer.clear',
  'timer.adjust',
  'lease.end',
  'approval.decide',
  'system.controller',
  'system.approval',
] as const satisfies readonly IntentType[]

/** Intents only the board daemon (origin "system") may send. */
export const SYSTEM_ONLY: ReadonlySet<IntentType> = new Set<IntentType>(['system.controller', 'system.approval'])

export const BOARD_ONLY: ReadonlySet<IntentType> = new Set<IntentType>(['approval.decide'])

/** Where an intent came from. "board" = touch on the board itself. */
export type Origin = 'controller' | 'board' | 'system'

export const LIMITS = {
  attentionMessageMax: 120,
  timerMinMs: 1_000,
  timerMaxMs: 7_200_000,
  timerAdjustMaxMs: 600_000,
  controllerNameMax: 40,
  deviceNameMax: 40,
} as const

export const PAIRING_ID_PATTERN = /^[A-Za-z0-9_-]{22}$/

export function isIntentType(t: string): t is IntentType {
  return (INTENT_TYPES as readonly string[]).includes(t)
}
