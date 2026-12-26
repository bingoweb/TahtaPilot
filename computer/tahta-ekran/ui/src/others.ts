// How the other boards are, as they were last seen from here. It is kept while the program runs, not longer.
import { ask as asked, Refused, tell } from './bridge.ts'
import { problems, type Problem } from './health.ts'
import { isOver } from './job.ts'
import { fold, why } from './text.ts'
import type { RequestName } from './requests.ts'
import type { BoardName, Disk, Health, Job, NewBoard, Offer, Scene, Status, Updates } from './types.ts'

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
  /** What came of the last thing that was done on several boards. */
  results: Record<string, Result>
  /** The installations on the other boards. */
  jobs: Record<string, Told>
}
/** `text` says what was done, or why not; `unknown` is one that may have done it and could not say so. */
export type Result = { state: 'busy' | 'done' | 'failed' | 'unknown'; text: string }

/** `job` is what was last heard, `at` this time; `text` is the end of one whose result is not known. `late`: not followed any more. */
export type Told = { at: number; job?: Job; text?: string; late?: boolean }

type Ask = typeof asked
let kept: Kept = { wrong: '', busy: false, at: 0, pictures: {}, results: {}, jobs: {} }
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

/** Looks at one board, and keeps what it says. */
const see = (id: string, ask: typeof asked): Promise<void> => once(id, async () => {
  const begun = clock()
  try {
    const look = await ask<Look>('pc.boards.look', { id }, false, 70_000)
    keep({ pictures: { ...kept.pictures, [id]: { look, at: Date.now(), wrong: '' } } })
    heard(id, look.status, begun, ask)
  } catch (e) {
    keep({ pictures: { ...kept.pictures, [id]: { at: 0, ...kept.pictures[id], wrong: why(e) } } })
  }
})

let turn = 0
/** When boards were switched off from here. */
const wentOff = new Map<string, number>()
const GOING = 2 * 60_000
/** Finds out which boards are online and looks at those of `ids`, each kept as soon as it is there. */
export async function lookAtAll(ids: string[], signal: AbortSignal, ask: typeof asked = asked): Promise<void> {
  turn += 1
  const mine = turn
  const begun = Date.now()
  keep({ busy: true, at: begun })
  const list = await ask<NewBoard[]>('pc.boards.find', {}, false, 120_000).then((found) => ({
    // The list may be older than the switching off.
    found: found.map((f) => ((wentOff.get(f.id) ?? 0) >= begun ? { ...f, online: false } : f)), wrong: '',
  }), (e: unknown) => ({ wrong: why(e) }))
  // A later round has a newer list.
  if (mine !== turn) return
  keep(list)
  if (!kept.wrong) {
    const online = ids.filter((id) => kept.found?.some((f) => f.id === id && f.online))
    // Once the page is closed nothing more is asked.
    await Promise.all(online.map((id) => coming.get(id) ?? four(async () => { if (!signal.aborted) await see(id, ask) })))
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

/** What may be done on several boards (others.rs), and how long that may take. */
export type Passed = Extract<RequestName, 'show.message' | 'show.page' | 'scene.get' | 'scene.run' | 'scene.set' | 'tasks.get' | 'tasks.set' | 'web.get' | 'web.set' | 'packages.store' | 'packages.install' | 'packages.upgrade' | 'packages.seen' | 'power.lock' | 'power.off'>
export const patience = (what: Passed) => (what === 'scene.run' ? 21 * 60_000 : what === 'packages.store' ? 170_000 : 60_000) + 10_000

/** Asks a board for something: the window's own over its own connection, another through the window. */
export function askBoard<T>(id: string, own: string, what: Passed, given: object, ask: typeof asked = asked): Promise<T> {
  return id === own ? ask<T>(what, given, true, patience(what)) : ask<T>('pc.boards.ask', { id, do: what, with: given }, true, patience(what))
}

type Single = {
  what: Passed
  with: object
  /** What stands on a board when it is done. */
  done: string
  /** What did not work although the board did it, or null. */
  missed?: (answer: unknown, id: string) => string | null
}
/** Several requests one after another to the board `id`; says what came of them, or nothing when the board's device tells it. */
export type Steps = (ask: <T>(what: Passed, given: object) => Promise<T>, id: string) => Promise<{ done: boolean; text: string }>
export type Work = Single | Steps
/** Refusals that come after a board was asked: it may have done it all the same. */
const UNSURE = new Set(['gecikti', 'kesildi'])
/** Why a question has no answer; what is said of a lost work would mislead. */
export const unanswered = (e: unknown): string => (e instanceof Refused && UNSURE.has(e.code) ? 'Tahtadan yanıt gelmedi.' : why(e))
export const isBusy = (b: BoardName) => kept.results[b.id]?.state === 'busy'
export type Outcome = { text: string; well: boolean }

let doing = 0
/** Does one thing on several boards, four at a time; one that is still at the last thing is left alone and named.
    It goes on when the page is left. Gives the sentence for all of them. */
export async function doOn(boards: BoardName[], own: string, work: Work, ask: typeof asked = asked, left: BoardName[] = [], did?: string): Promise<Outcome> {
  const free = boards.filter((b) => !isBusy(b))
  const names = (all: BoardName[], state: Result['state']) => all.filter((b) => ended.get(b.id) === state).map((b) => b.name)
  const ended = new Map<string, Result['state']>()
  const skipped = [...left, ...boards.filter(isBusy)].map((b) => b.name)
  if (free.length) {
    const still = Object.entries(kept.results).filter(([, r]) => r.state === 'busy')
    keep({ results: { ...Object.fromEntries(still), ...Object.fromEntries(free.map((b) => [b.id, { state: 'busy', text: '' } as const])) } })
    // The window warns before it closes: those that wait their turn are known only here.
    doing += 1
    if (doing === 1) tell('boards.doing', { on: true })
    const next = atMost(4)
    await Promise.all(free.map((b) => next(async () => {
      const result = await doOne(b, own, work, ask)
      ended.set(b.id, result.state)
      if (typeof work !== 'function' && work.what === 'power.off') leaves(b.id, result.state)
      const { [b.id]: _, ...rest } = kept.results
      keep({ results: result.text ? { ...rest, [b.id]: result } : rest })
    })))
    doing -= 1
    if (!doing) tell('boards.doing', { on: false })
  }
  const done = names(free, 'done').length
  return { text: outcome({ done, failed: names(free, 'failed'), unknown: names(free, 'unknown'), skipped, did }), well: done === free.length && !skipped.length }
}

async function doOne(board: BoardName, own: string, work: Work, ask: typeof asked): Promise<Result> {
  // Whether something was changed there, or may have been.
  let touched = false
  const via = async <T,>(what: Passed, given: object): Promise<T> => {
    const changes = !what.endsWith('.get') && what !== 'packages.store'
    try {
      const answer = await askBoard<T>(board.id, own, what, given, ask)
      touched ||= changes
      return answer
    } catch (e) {
      touched ||= changes && e instanceof Refused && UNSURE.has(e.code)
      throw e
    }
  }
  try {
    if (typeof work === 'function') {
      const { done, text } = await work(via, board.id)
      return { state: done ? 'done' : 'failed', text }
    }
    const answer = await via(work.what, work.with)
    const missed = work.missed?.(answer, board.id)
    return missed ? { state: 'failed', text: missed } : { state: 'done', text: work.done }
  } catch (e) {
    if (touched) return { state: 'unknown', text: 'Tahtadan yanıt gelmedi; iş yapılmış olabilir. Yinelemeden önce tahtaya bakın.' }
    // Only a question was lost: what is said of a lost work would mislead.
    if (e instanceof Refused && UNSURE.has(e.code)) return { state: 'failed', text: 'Tahtadan yanıt gelmedi; hiçbir şey değiştirilmedi.' }
    return { state: 'failed', text: why(e) }
  }
}

/** A board that was switched off counts as off at once, and all are looked at again in a minute. */
function leaves(id: string, state: Result['state']): void {
  if (state === 'failed') return
  wentOff.set(id, Date.now())
  const found = state === 'done' ? kept.found?.map((f) => (f.id === id ? { ...f, online: false } : f)) : kept.found
  keep({ ...(found && { found }), at: Math.min(kept.at, Date.now() - EVERY + 60_000) })
}

export function outcome({ done, failed = [], unknown = [], skipped = [], did = 'yapıldı' }: { done: number; did?: string | undefined; failed?: string[]; unknown?: string[]; skipped?: string[] }): string {
  const parts = [
    done && `${done} tahtada ${did}`,
    failed.length && `${failed.length} tahtada yapılamadı: ${failed.join(', ')}`,
    unknown.length && `${unknown.length} tahtada sonuç bilinmiyor: ${unknown.join(', ')}`,
    skipped.length && `${skipped.length} tahtada önceki iş sürdüğü için yapılmadı: ${skipped.join(', ')}`,
  ].filter(Boolean)
  return `${parts.join(done && parts.length === 2 ? ', ' : '; ')}.`
}

/** Takes away what came of the last thing, but not of one that goes on. */
export const forgetResults = (): void => keep({
  results: Object.fromEntries(Object.entries(kept.results).filter(([, r]) => r.state === 'busy')),
  jobs: Object.fromEntries(Object.entries(kept.jobs).filter(([, t]) => !t.text || t.late)),
})

/** The scenes of several boards by name, with the boards that have them; those that most have come first. */
export function scenesOf(all: { id: string; scenes: Scene[] }[]): { name: string; on: string[] }[] {
  const names = [...new Set(all.flatMap((b) => b.scenes.map((s) => s.name)))]
  return names.map((name) => ({ name, on: all.filter((b) => b.scenes.some((s) => s.name === name)).map((b) => b.id) })).toSorted((a, b) => b.on.length - a.on.length)
}

/** Switches boards off once the user is sure; `maybeOn` are all that are on or may be. Those that are still at the last
    thing or install something are neither asked about nor switched off, also when they are done before the answer; `ownJob`
    is what the window's own board installs. */
export async function switchOff(boards: BoardName[], maybeOn: BoardName[], own: string, ownJob: Job | null | undefined, sure: (question: ReturnType<typeof offQuestion>) => Promise<boolean>, ask: typeof asked = asked): Promise<Outcome | null> {
  // A Windows board of an older version would go off in the middle of it.
  const installs = ({ id }: BoardName) => {
    const told = kept.jobs[id]
    const job = id === own ? ownJob : told?.late ? null : told?.job
    return Boolean(job && !isOver(job))
  }
  const left = boards.filter((b) => isBusy(b) || installs(b))
  const free = boards.filter((b) => !left.includes(b))
  const staying = maybeOn.filter((b) => !free.some((f) => f.id === b.id) && Date.now() - (wentOff.get(b.id) ?? 0) > GOING)
  if (free.length && !(await sure(offQuestion(free, staying.length)))) return null
  return doOn(free, own, { what: 'power.off', with: {}, done: 'Tahta kapanıyor.' }, ask, left)
}

/** The question before boards are switched off; `staying` is how many others stay online, or may. */
export function offQuestion(chosen: BoardName[], staying: number): { title: string; text: string; list: string[]; yes: string; danger: true } {
  const mark = (b: BoardName) => (b.wakes ? (b.usb ? ' (uzaktan açılmayabilir)' : '') : ' (uzaktan açılamaz)')
  const text = ['Kaydedilmemiş çalışmalar kaybolur.']
  if (chosen.some(mark)) text.push('İşaretli tahtaları yeniden açmak için başına gitmeniz gerekebilir.')
  if (!staying) text.push('Açık tahta kalmıyor; bu durumda hiçbiri buradan yeniden açılamaz.')
  return { title: `${chosen.length} tahta kapatılsın mı?`, text: text.join(' '), list: chosen.map((b) => b.name + mark(b)), yes: 'Kapat', danger: true }
}

/** A program, with its package on each board that offers it, and the boards that have it. A Windows board calls it otherwise. */
export type Offered = Pick<Offer, 'name' | 'kind'> & { packages: Record<string, string>; installed: string[] }
/** The lists of several boards as one, each program once; each board begins with the most used. The package decides; by its
    name a program is known only where a Windows board is one of the two, and never on a board that lists both. */
export function offersOf(all: { id: string; offers: Offer[]; windows: boolean }[]): Offered[] {
  const byPackage = new Map<string, Offered & { windows: boolean }>()
  for (const { id, offers, windows } of all) {
    for (const { package: pack, name, kind, installed } of offers) {
      const one = byPackage.get(pack) ?? { name, kind, packages: {}, installed: [], windows }
      byPackage.set(pack, one)
      one.packages[id] = pack
      if (installed) one.installed.push(id)
    }
  }
  const joined: (Offered & { windows: boolean })[] = []
  for (const row of byPackage.values()) {
    const same = joined.find((o) => (o.windows || row.windows) && fold(o.name) === fold(row.name) && !Object.keys(row.packages).some((id) => id in o.packages))
    if (!same) {
      joined.push(row)
      continue
    }
    Object.assign(same.packages, row.packages)
    same.installed.push(...row.installed)
    same.windows ||= row.windows
  }
  return joined.map(({ windows: _, ...offer }) => offer)
}

/** Whom a chosen program goes `to`; `none` cannot get it, and of the `lost` nobody knows. */
export type Aim = { to: BoardName[]; none: BoardName[]; lost: BoardName[] }
export function aimOf(offer: Offered, chosen: BoardName[], answered: string[]): Aim {
  const known = chosen.filter((b) => answered.includes(b.id))
  return {
    to: known.filter((b) => b.id in offer.packages && !offer.installed.includes(b.id)),
    none: known.filter((b) => !(b.id in offer.packages)),
    lost: chosen.filter((b) => !answered.includes(b.id)),
  }
}

/** The chosen boards that have updates waiting and no installation going on. */
export const behindOf = <T extends { board: BoardName; look: Look | undefined; job: Job | null | undefined }>(all: T[], chosen: BoardName[]): T[] =>
  all.filter((b) => chosen.some((c) => c.id === b.board.id) && b.look?.updates?.waiting.length && !(b.job && !isOver(b.job)))

const LOOKS = 30_000
const HOUR = 60 * 60_000
/** The installations that are looked at again and again, each by one round of its own. */
const following = new Map<string, object>()
/** A look that was begun before this knows nothing yet of what was asked of the board. */
const asOf = new Map<string, number>()
/** Of this program: the computer's own may be set back. */
const clock = () => performance.now()

/** Where the board itself tells what was installed. */
const where = (id: string) => (kept.pictures[id]?.look?.status?.os === 'windows' ? 'tahtanın “Kur ve kaldır” sayfasında' : 'tahtanın “Güncellemeler” sayfasında')
const note = (id: string, told: Told) => keep({ jobs: { ...kept.jobs, [id]: told } })
function drop(id: string): void {
  const { [id]: _, ...rest } = kept.jobs
  keep({ jobs: rest })
}

/** Looks every half minute until the installation is over, an hour at most: it runs on the board, whether or not anybody looks. */
async function follow(id: string, ask: Ask): Promise<void> {
  if (following.has(id)) return
  const mine = {}
  following.set(id, mine)
  const end = clock() + HOUR
  for (;;) {
    await new Promise((done) => setTimeout(done, LOOKS))
    if (following.get(id) !== mine) return
    await lookOnce(id, ask)
    if (following.get(id) !== mine) return
    if (clock() >= end) {
      following.delete(id)
      const text = kept.pictures[id]?.wrong ? `Kurulumun sonucu alınamadı; ${where(id)} görebilirsiniz.` : `Kurulum hâlâ sürüyor; sonucu ${where(id)} görebilirsiniz.`
      return note(id, { at: clock(), ...kept.jobs[id], text, late: true })
    }
  }
}
const lookOnce = (id: string, ask: Ask): Promise<void> => coming.get(id) ?? four(() => see(id, ask))

/** What a look that was begun at `asked` says of the installation. An end stays until the user has seen it, also when the
    board was switched off meanwhile and has forgotten it. */
function heard(id: string, status: Status | null, asked: number, ask: Ask): void {
  if (!status || asked <= (asOf.get(id) ?? -1)) return
  const was = kept.jobs[id]
  if (status.job) {
    const over = isOver(status.job)
    // An hour was enough for this one, not for another that was begun since.
    const late = was?.late && !over && (!was.job || (was.job.work === status.job.work && was.job.package === status.job.package))
    note(id, { at: asked, job: status.job, ...(late && { late }) })
    if (over) following.delete(id)
    else if (!late) void follow(id, ask)
    return
  }
  following.delete(id)
  if (!was?.job) return
  // Measured when the answer is here: rather one end too many than one that nobody read.
  const restarted = status.up != null && status.up * 1000 < clock() - was.at
  if (!isOver(was.job)) {
    note(id, { at: asked, text: restarted ? `Tahta kurulum sırasında yeniden başlamış; kurulum yarım kalmış olabilir. Sonucuna ${where(id)} bakın.` : `Kurulum bitti; sonucunu ${where(id)} görebilirsiniz.` })
  // A Windows board also forgets it when its own program is renewed.
  } else if (!restarted && status.os !== 'windows') drop(id)
}

/** Begins an installation on each board and follows it there; `packageOn` names the package on each board, `not` says why one is left out. */
export function begin(what: 'packages.install' | 'packages.upgrade', own: string, packageOn?: Record<string, string>, not: Record<string, string> = {}, ask: Ask = asked): Steps {
  return async (via, id) => {
    const no = not[id]
    if (no) return { done: false, text: no }
    const pack = packageOn?.[id]
    try {
      await via(what, pack ? { package: pack } : {})
    } catch (e) {
      // It may have begun all the same: then a look finds it, but not one that is on its way already.
      if (id !== own && e instanceof Refused && UNSURE.has(e.code)) void Promise.resolve(coming.get(id)).then(() => lookOnce(id, ask))
      throw e
    }
    // The window's own board tells it by itself.
    if (id !== own) {
      following.delete(id)
      asOf.set(id, clock())
      note(id, { at: clock(), job: { work: what === 'packages.install' ? 'install' : 'upgrade', package: pack ?? '', state: 'starting' } })
      void follow(id, ask)
    }
    return { done: true, text: '' }
  }
}
/** What `doOn` says of those that did. */
export const BEGUN = 'kurulum başladı'

/** The user has read how an installation ended: the board forgets it, and so does this page. */
export async function jobSeen(id: string, own: string, ask: Ask = asked): Promise<void> {
  try {
    await askBoard(id, own, 'packages.seen', {}, ask)
  } catch (e) {
    // One that is off tells it once more when it still knows it.
    if (id === own || !(e instanceof Refused) || e.code !== 'tahta-ulasilmadi') throw e
  }
  if (id === own) return
  asOf.set(id, clock())
  drop(id)
}
