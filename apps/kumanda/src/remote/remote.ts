import type { Action, BoardStateV2, LaunchableApp, ProgramKind, WindowInfo } from '@tahtapilot/protocol'
import type { IconName } from '@tahtapilot/assets'
import { strings } from '@tahtapilot/theme'

// A program kind or launcher entry without its Turkish name is a compile error.
const NEXT: Record<ProgramKind, string> = strings.remote.next
const PREV: Record<ProgramKind, string> = strings.remote.prev
export const APP_NAMES: Record<LaunchableApp, string> = strings.apps

export type Media = NonNullable<BoardStateV2['media']>

/** One button of the remote pad. */
export type PadKey = { action: Action; label: string; icon: IconName }

/**
 * The remote pad for the front program. Mirrors the board agent's key map
 * (board/tahtapilot-masaustu/src/kind.rs `plan`): only actions that do
 * something for that kind are offered. `step` is the big previous/next pair,
 * `view` the three keys under it, `more` what opens with "Diğer".
 */
export function padFor(kind: ProgramKind, isFullscreen = false): { step: [PadKey, PadKey]; view: PadKey[]; more: PadKey[] } {
  const r = strings.remote
  const step: [PadKey, PadKey] = [
    { action: 'prev', label: PREV[kind], icon: 'onceki' },
    { action: 'next', label: NEXT[kind], icon: 'sonraki' },
  ]
  const first: PadKey = { action: 'first', label: r.first, icon: 'ilk' }
  const last: PadKey = { action: 'last', label: r.last, icon: 'son' }
  const zoomOut: PadKey = { action: 'zoomOut', label: r.zoomOut, icon: 'uzaklastir' }
  const zoomIn: PadKey = { action: 'zoomIn', label: r.zoomIn, icon: 'yakinlastir' }
  const zoomFit: PadKey = { action: 'zoomFit', label: r.zoomFit, icon: 'sigdir' }
  // The board ends a running slideshow with the same action that starts it.
  const slideshow = isFullscreen ? r.presentEnd : r.present
  const fullscreen: PadKey = { action: 'fullscreen', label: kind === 'slides' ? slideshow : r.fullscreen, icon: 'tam-ekran' }
  switch (kind) {
    case 'pdf':
    case 'browser':
    case 'image':
      return { step, view: [fullscreen, zoomOut, zoomIn], more: [first, last, zoomFit] }
    case 'slides':
      return { step, view: [fullscreen, zoomOut, zoomIn], more: [first, last] }
    case 'document':
    case 'sheet':
      return { step, view: [fullscreen, first, last], more: [] }
    case 'media':
      return {
        step,
        view: [
          { action: 'seekBack', label: r.seekBack, icon: 'geri-sar' },
          { action: 'seekForward', label: r.seekForward, icon: 'ileri-sar' },
          fullscreen,
        ],
        more: [],
      }
    case 'other':
      return { step, view: [fullscreen, zoomOut, zoomIn], more: [] }
  }
}

/** The open programs as the teacher looks for them: the front one, then the newest, minimized ones last. */
export function openPrograms(state: BoardStateV2 | null): WindowInfo[] {
  const front = state?.focus?.window
  const rank = (w: WindowInfo) => w.id === front ? 0 : w.minimized ? 2 : 1
  return (state?.windows ?? []).toReversed().toSorted((a, b) => rank(a) - rank(b))
}

/** A window class (WM_CLASS) as the teacher knows the program. */
export function appLabel(app: string): string {
  return strings.windowApps[app.toLowerCase()] ?? strings.apps[app as LaunchableApp] ?? app
}

/** `m:ss` (or `h:mm:ss`), as the board's own players write it. */
export function mediaClock(ms: number): string {
  const total = Math.max(0, Math.floor(ms / 1000))
  const h = Math.floor(total / 3600)
  const m = Math.floor((total % 3600) / 60)
  const s = String(total % 60).padStart(2, '0')
  return h > 0 ? `${h}:${String(m).padStart(2, '0')}:${s}` : `${m}:${s}`
}

/**
 * When the board last told where the film is. Any change of its state makes a
 * new `media`; only one that says something else is a new report.
 */
export function mediaReport(last: { report: string; at: number }, media: Media | null | undefined, now: number) {
  const report = media ? `${media.status} ${media.positionMs} ${media.lengthMs}` : ''
  return last.report === report ? last : { report, at: now }
}

/** Where a film is `sinceMs` after the board told its position. */
export function playedMs(media: Media, sinceMs: number): number {
  const at = (media.positionMs ?? 0) + (media.status === 'playing' ? Math.max(0, sinceMs) : 0)
  return Math.min(at, media.lengthMs ?? at)
}

/** Whole seconds until `at` (board clock, epoch ms), never negative. */
export function secondsUntil(at: number, now: number): number {
  return Math.max(0, Math.ceil((at - now) / 1000))
}

/** The launcher, grouped as a teacher looks for things. */
export const APP_GROUPS: readonly { key: keyof typeof strings.windows.groups; apps: readonly LaunchableApp[] }[] = [
  {
    key: 'lesson',
    apps: ['tr.org.pardus.pen', 'tr.org.pardus.eta-screen-cover', 'tr.org.pardus.eta.count', 'eta-keyboard',
      'org.gnome.Calculator', 'com.github.xournalpp.xournalpp', 'com.github.maoschanz.drawing'],
  },
  {
    key: 'office',
    apps: ['onlyoffice-desktopeditors', 'libreoffice-writer', 'libreoffice-calc', 'libreoffice-impress', 'org.gnome.Evince'],
  },
  { key: 'web', apps: ['google-chrome', 'firefox-esr', 'google-earth-pro', 'vlc'] },
  { key: 'pardus', apps: ['e-tahta', 'mikroskop-tahta', 'okuyorum', 'nemo'] },
]

/** The front window, if the board reports one that is still listed. */
export function frontWindow(state: BoardStateV2 | null) {
  const focus = state?.focus
  if (!focus) return null
  return { ...focus, app: state.windows.find((w) => w.id === focus.window)?.app ?? null }
}
