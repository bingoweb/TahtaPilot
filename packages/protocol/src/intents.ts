// Mirrors contracts/schema/intents.schema.json.
// Adding a type: docs/CONVENTIONS.md "Sözleşme değişikliği sırası".

export const MATERIAL_ID_PATTERN = /^[A-Za-z0-9_-]{22}$/
export const MEDIA = ['pdf', 'image', 'video', 'audio'] as const
export type Media = (typeof MEDIA)[number]
export const ZOOM_LEVELS = [1, 1.5, 2, 3] as const
export type ZoomLevel = (typeof ZOOM_LEVELS)[number]
export const MATERIAL_EXTENSIONS = {
  pdf: ['pdf'],
  office: ['docx', 'doc', 'odt', 'rtf', 'txt', 'pptx', 'ppt', 'ppsx', 'odp', 'xlsx', 'xls', 'ods'],
  image: ['jpg', 'png', 'webp', 'gif'],
  video: ['mp4', 'webm', 'mov'],
  audio: ['mp3', 'm4a', 'wav', 'ogg'],
} as const
export type MaterialExtension = (typeof MATERIAL_EXTENSIONS)[keyof typeof MATERIAL_EXTENSIONS][number]

export type IntentArgs = {
  'scene.idle': Record<string, never>
  'screen.blank': Record<string, never>
  'screen.freeze': Record<string, never>
  'screen.show': Record<string, never>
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
  'content.open': { materialId: string; media: Media }
  'content.page': { delta: -1 | 1 } | { to: number }
  'content.zoom': { level: ZoomLevel }
  'content.play': Record<string, never>
  'content.pause': Record<string, never>
  'content.close': Record<string, never>
  'content.pages': { materialId: string; count: number }
  'content.link': { url: string }
  'system.material':
    | { materialId: string; status: 'downloading' | 'converting' }
    | { materialId: string; status: 'failed'; reason: 'download' | 'checksum' | 'convert' | 'unsupported' }
    | { materialId: string; status: 'ready'; media: Media }
  'system.incoming': { materialId: string; ext: MaterialExtension; size: number; sha256: string }
}

export type IntentType = keyof IntentArgs

export const INTENT_TYPES = [
  'scene.idle',
  'screen.blank',
  'screen.freeze',
  'screen.show',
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
  'content.open',
  'content.page',
  'content.zoom',
  'content.play',
  'content.pause',
  'content.close',
  'content.pages',
  'content.link',
  'system.material',
  'system.incoming',
] as const satisfies readonly IntentType[]

/** Intents only the board daemon (origin "system") may send. */
export const SYSTEM_ONLY: ReadonlySet<IntentType> = new Set<IntentType>(['system.controller', 'system.approval', 'system.material'])

export const BOARD_ONLY: ReadonlySet<IntentType> = new Set<IntentType>(['approval.decide', 'content.pages'])

/** Where an intent came from. "board" = touch on the board itself. */
export type Origin = 'controller' | 'board' | 'system'

export const LIMITS = {
  attentionMessageMax: 120,
  timerMinMs: 1_000,
  timerMaxMs: 7_200_000,
  timerAdjustMaxMs: 600_000,
  controllerNameMax: 40,
  deviceNameMax: 40,
  pageCountMax: 2000,
  urlMax: 2048,
} as const

export const PAIRING_ID_PATTERN = /^[A-Za-z0-9_-]{22}$/

export function isIntentType(t: string): t is IntentType {
  return (INTENT_TYPES as readonly string[]).includes(t)
}
