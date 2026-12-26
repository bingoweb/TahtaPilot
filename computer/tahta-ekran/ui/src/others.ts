// How the other boards are, as they were last seen from here. It is kept while the program runs, not longer.
import { ask as asked } from './bridge.ts'
import { problems, type Problem } from './health.ts'
import { why } from './text.ts'
import type { Disk, Health, NewBoard, Status, Updates } from './types.ts'

/** What a board gave; null for what it did not. */
export type Look = { status: Status | null; health: Health | null; updates: Updates | null; disks: Disk[] | null }
/** The last look at a board; `wrong` is why the newest try brought none. */
export type Picture = { look?: Look; at: number; wrong: string }
export type Kept = {
  found?: NewBoard[]
  /** Why the list could not be had. */
  wrong: string
  busy: boolean
  /** When it was last begun. */
  at: number
  pictures: Record<string, Picture>
}

let kept: Kept = { wrong: '', busy: false, at: 0, pictures: {} }
const drawn = new Set<() => void>()
export const keptNow = (): Kept => kept
export function onKept(draw: () => void): () => void {
  drawn.add(draw)
  return () => drawn.delete(draw)
}
function keep(part: Partial<Kept>): void {
  kept = { ...kept, ...part }
  for (const draw of drawn) draw()
}

/** Runs what it is given, never more than `most` at a time, in the order it came. */
export function atMost(most: number): <T>(work: () => Promise<T>) => Promise<T> {
  let running = 0
  const waiting: (() => void)[] = []
  return async (work) => {
    if (running < most) running += 1
    else {
      const { promise, resolve } = Promise.withResolvers<void>()
      waiting.push(resolve)
      await promise
    }
    try {
      return await work()
    } finally {
      const next = waiting.shift()
      if (next) next()
      else running -= 1
    }
  }
}
const four = atMost(4)

/** What is on its way: a page that was closed and opened again does not ask twice. */
const coming = new Map<string, Promise<void>>()
function once(key: string, work: () => Promise<void>): Promise<void> {
  const there = coming.get(key)
  if (there) return there
  const mine = work().finally(() => coming.delete(key))
  coming.set(key, mine)
  return mine
}

let turn = 0
/** Finds out which boards are online and looks at those of `ids`, each kept as soon as it is there. */
export async function lookAtAll(ids: string[], signal: AbortSignal, ask: typeof asked = asked): Promise<void> {
  turn += 1
  const mine = turn
  keep({ busy: true, at: Date.now() })
  const list = await ask<NewBoard[]>('pc.boards.find', {}, false, 120_000).then((found) => ({ found, wrong: '' }), (e: unknown) => ({ wrong: why(e) }))
  // A later round has a newer list.
  if (mine !== turn) return
  keep(list)
  const see = (id: string) => once(id, async () => {
    try {
      const look = await ask<Look>('pc.boards.look', { id }, false, 70_000)
      keep({ pictures: { ...kept.pictures, [id]: { look, at: Date.now(), wrong: '' } } })
    } catch (e) {
      keep({ pictures: { ...kept.pictures, [id]: { at: 0, ...kept.pictures[id], wrong: why(e) } } })
    }
  })
  if (!kept.wrong) {
    const online = ids.filter((id) => kept.found?.some((f) => f.id === id && f.online))
    // Once the page is closed nothing more is asked.
    await Promise.all(online.map((id) => coming.get(id) ?? four(async () => { if (!signal.aborted) await see(id) })))
  }
  if (mine === turn) keep({ busy: false })
}

export const EVERY = 5 * 60_000
/** Whether it is time to look again. */
export const due = (now: number): boolean => !kept.busy && now - kept.at >= EVERY

const NOTHING: Health = { failed: [], heat: [], start: null, boots: [], killed: [], memory: [], usb: [] }
/** What is wrong now, the worst first; what has passed is left to the board's own page. */
export const wrongNow = (look: Pick<Look, 'status' | 'health' | 'disks'>): Problem[] =>
  problems(look.health ?? NOTHING, look.status, look.disks ?? []).filter((p) => !p.past)

/** Everything a warning could come from is known. */
export const whole = (look: Pick<Look, 'status' | 'health' | 'disks'>): boolean => Boolean(look.status && look.health && look.disks)

/** One board in the sentence: `online` is undefined for one nobody knows of, `whole` false when some of it could not be had. */
export type Counted = { online: boolean | undefined; reached: boolean; whole: boolean; warnings: number }
export function sentence(all: Counted[]): string {
  const online = all.filter((b) => b.online)
  // What an unreached board said earlier is no warning of now.
  const wrong = online.filter((b) => b.reached && b.warnings > 0).length
  const missed = all.filter((b) => b.online !== false && !b.reached).length
  const well = online.length === all.length && !wrong && online.every((b) => b.reached && b.whole)
  if (all.length === 1) {
    if (missed) return 'Tahtaya ulaşılamadı.'
    if (!online.length) return 'Tahta kapalı ya da internete bağlı değil.'
    return well ? 'Tahta açık, sorun yok.' : `Tahta açık; ${wrong ? 'uyarı var' : 'uyarı yok'}.`
  }
  if (well) return `${all.length} tahtanın tümü açık, sorun yok.`
  return `${all.length} tahtadan ${online.length} tanesi açık; ${wrong ? `${wrong} tanesinde uyarı var` : 'uyarı yok'}.${missed ? ` ${missed} tanesine ulaşılamadı.` : ''}`
}
