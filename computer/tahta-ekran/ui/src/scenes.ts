// Scenes: what a step is called, what it needs, and the ready ones.
import type { IconName } from '@tahtapilot/assets'
import { ask } from './bridge.ts'
import { address } from './commands.ts'
import type { Ability } from './requests.ts'
import { say } from './state.ts'
import { refusal, why } from './text.ts'
import type { Ran, Scene, Step } from './types.ts'

export const MOST = { scenes: 24, steps: 20, name: 40, message: 300 }

/** In the order they are offered; `blank` is what a new one begins with. */
export const KINDS: Record<Step['do'], { label: string; icon: IconName; blank: Step }> = {
  unlock: { label: 'Kilidi aç', icon: 'kilit', blank: { do: 'unlock' } },
  close: { label: 'Açık pencereleri kapat', icon: 'kapat', blank: { do: 'close' } },
  program: { label: 'Program aç', icon: 'pencere', blank: { do: 'program', id: '' } },
  page: { label: 'Web sayfası aç', icon: 'dunya', blank: { do: 'page', address: '' } },
  file: { label: 'Dosya aç', icon: 'dosya', blank: { do: 'file', path: '' } },
  message: { label: 'Mesaj göster', icon: 'mesaj', blank: { do: 'message', text: '', stays: false } },
  volume: { label: 'Sesi ayarla', icon: 'ses', blank: { do: 'volume', level: 40 } },
  mute: { label: 'Sesi kapat', icon: 'sessiz', blank: { do: 'mute' } },
  brightness: { label: 'Parlaklığı ayarla', icon: 'tahta', blank: { do: 'brightness', level: 100 } },
  night: { label: 'Gece ışığı', icon: 'gorsel', blank: { do: 'night', on: true } },
  wait: { label: 'Bekle', icon: 'gecmis', blank: { do: 'wait', seconds: 5 } },
  lock: { label: 'Ekranı kilitle', icon: 'kilit', blank: { do: 'lock' } },
}

export const READY: Scene[] = [
  { name: 'Derse başla', steps: [{ do: 'unlock' }, { do: 'close' }, { do: 'volume', level: 40 }, { do: 'brightness', level: 100 }] },
  { name: 'Sunum', steps: [{ do: 'close' }, { do: 'night', on: false }, { do: 'brightness', level: 100 }, { do: 'volume', level: 60 }] },
  { name: 'Sınav', steps: [{ do: 'close' }, { do: 'mute' }, { do: 'message', text: 'Sınav başladı. Başarılar!', stays: true }] },
  { name: 'Ders bitti', steps: [{ do: 'close' }, { do: 'mute' }, { do: 'lock' }] },
]

/** The ready ones as far as the board can do their steps. */
export function readyFor(can: (request: Ability) => boolean): Scene[] {
  return READY.map((s) => ({ ...s, steps: s.steps.filter((step) => can(`step.${step.do}`)) })).filter((s) => s.steps.length > 0)
}

/** A file of the board: from its root, or from a drive on Windows. */
const FILE = /^(\/|[A-Za-z]:\/)/

/** As the board takes it: Windows copies a path in quotes and with `\`. */
export function filePath(text: string): string {
  const path = text.trim().replace(/^"(.*)"$/, '$1').trim()
  return /^[A-Za-z]:\\/.test(path) ? path.replaceAll('\\', '/') : path
}

/** What a step is done with, or '' when its name says it all. */
export function detail(step: Step, names: Record<string, string>): string {
  switch (step.do) {
    case 'program': return names[step.id] ?? step.id.replace(/\.desktop.*/, '')
    case 'page': return step.address.replace(/^https?:\/\/(www\.)?/i, '').replace(/\/$/, '')
    case 'file': return step.path.slice(step.path.lastIndexOf('/') + 1)
    case 'message': return `“${step.text}”`
    case 'volume': case 'brightness': return `%${step.level}`
    case 'night': return step.on ? 'açık' : 'kapalı'
    case 'wait': return `${step.seconds} sn`
    default: return ''
  }
}

export const sentence = (step: Step, names: Record<string, string>) => [KINDS[step.do].label, detail(step, names)].filter(Boolean).join(' ')

/** As the board takes it; null when something is missing. */
export function ready(step: Step): Step | null {
  switch (step.do) {
    case 'program': return step.id ? step : null
    case 'page': {
      const whole = address(step.address)
      return whole ? { ...step, address: whole } : null
    }
    case 'file': {
      const path = filePath(step.path)
      return FILE.test(path) ? { ...step, path } : null
    }
    case 'message': {
      const text = step.text.replaceAll('\t', ' ').trim()
      return text && [...text].length <= MOST.message ? { ...step, text } : null
    }
    default: return step
  }
}

/** A name that none of them has yet: "Sınav 2". */
export function free(name: string, all: Scene[]): string {
  const taken = new Set(all.map((s) => s.name))
  for (let n = 1; ; n++) {
    const next = n === 1 ? name : `${name} ${n}`
    if (!taken.has(next)) return next
  }
}

/** What did not work, as a sentence; null when all of it did. */
export function missed(scene: Scene, { failed }: Ran, names: Record<string, string>): string | null {
  if (!failed.length) return null
  const all = failed.map(({ step: at, error, detail: more }) => {
    const step = scene.steps[at]
    if (!step) return refusal(error, more)
    return `${sentence(step, names)}: ${refusal(error, more)}`
  })
  return `“${scene.name}” çalıştı ama ${failed.length} adım yapılamadı. ${all.join(' ')}`
}

/** It goes on when its page is left. */
export async function run(scene: Scene, names: Record<string, string>): Promise<void> {
  say(`“${scene.name}” tahtada çalışıyor.`, 'busy')
  try {
    const not = missed(scene, await ask<Ran>('scene.run', { name: scene.name }), names)
    say(not ?? `“${scene.name}” tamamlandı.`, not ? 'failed' : 'done')
  } catch (error) {
    say(why(error), 'failed')
  }
}
