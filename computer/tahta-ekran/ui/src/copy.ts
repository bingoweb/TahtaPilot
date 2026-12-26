// What stands on one board, given to others: scenes, the automatic tasks, the browsers' rules.
import { Refused } from './bridge.ts'
import type { Steps } from './others.ts'
import { MOST } from './scenes.ts'
import type { Scene, Settings, Tasks, Web, WebRules } from './types.ts'

/** One of the same name is replaced where it stands; the others come after what is there. */
export function joined(there: Scene[], copied: Scene[]): Scene[] {
  const fresh = copied.filter((c) => !there.some((s) => s.name === c.name))
  return [...there.map((s) => copied.find((c) => c.name === s.name) ?? s), ...fresh]
}

/** The same value, whatever order a board writes its fields in. */
export function same(a: unknown, b: unknown): boolean {
  if (typeof a !== 'object' || typeof b !== 'object' || !a || !b) return a === b
  if (Array.isArray(a) !== Array.isArray(b)) return false
  const [one, other] = [a as Record<string, unknown>, b as Record<string, unknown>]
  const keys = Object.keys(one)
  return keys.length === Object.keys(other).length && keys.every((k) => k in other && same(one[k], other[k]))
}

const not = (text: string) => ({ done: false, text })
const DIFFERS = not('Tahta kabul etti ama geri okununca başka çıktı. Tahtanın kendi sayfasından bakın.')
const refused = (e: unknown, ...codes: string[]): e is Refused => e instanceof Refused && codes.includes(e.code)

export function copyScenes(scenes: Scene[]): Steps {
  const done = { done: true, text: scenes.length > 1 ? `${scenes.length} senaryo kopyalandı.` : 'Senaryo kopyalandı.' }
  return async (ask) => {
    for (let again = false; ; again = true) {
      const was = await ask<Scene[]>('scene.get', {})
      const all = joined(was, scenes)
      if (all.length > MOST.scenes) return not(`Tahtada en çok ${MOST.scenes} senaryo olabilir.`)
      try {
        await ask('scene.set', { was, scenes: all })
      } catch (e) {
        // Changed there between the two: once more with what it has now.
        if (!again && refused(e, 'senaryo-degisti')) continue
        if (refused(e, 'istek')) return not('Senaryolardaki bir adımı bu tahta yapamıyor; hiçbiri kopyalanmadı.')
        throw e
      }
      return same(await ask('scene.get', {}), all) ? done : DIFFERS
    }
  }
}

/** Without `changed`, which each board writes itself. */
function plans({ clean, prepare, off }: Settings, withOff: boolean): Settings {
  return { clean, prepare, ...(withOff && off && { off }) }
}

export function copyTasks(settings: Settings): Steps {
  return async (ask) => {
    // An older board does not know the switching off, and refuses it.
    const off = Boolean(settings.off && (await ask<Tasks>('tasks.get', {})).settings.off)
    const given = plans(settings, off)
    // On Pardus `program` stands for all that may go wrong there; only the refused programs leave everything as it was.
    try {
      await ask('tasks.set', { settings: given })
    } catch (e) {
      if (refused(e, 'istek') || (refused(e, 'program') && e.detail.includes('wrong programs'))) return not('Tahta bu görevleri kabul etmedi; hiçbiri değişmedi. Sabah açılacak programlar orada başka adla kayıtlı olabilir.')
      throw e
    }
    if (!same(plans((await ask<Tasks>('tasks.get', {})).settings, off), given)) return DIFFERS
    return { done: true, text: settings.off && !off ? 'Otomatik görevler kopyalandı; akşam kapanması bu tahtanın sürümünde yok.' : 'Otomatik görevler kopyalandı.' }
  }
}

/** `home`: this board can set the first page. One that cannot knows nothing of it, and leaves the other's alone. */
export function copyRules(rules: WebRules, home: boolean): Steps {
  return async (ask) => {
    const given = home ? rules : { ...rules, home: (await ask<Web>('web.get', {})).rules.home }
    try {
      await ask('web.set', given)
    } catch (e) {
      if (refused(e, 'istek') && e.detail === 'home') return not('Bu tahtada açılış sayfası ayarlanamıyor; hiçbir kural değişmedi.')
      throw e
    }
    return same((await ask<Web>('web.get', {})).rules, given) ? { done: true, text: 'Tarayıcı kuralları kopyalandı.' } : DIFFERS
  }
}
