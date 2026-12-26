// What the board and the window last said, for every page.
import { useCallback, useEffect, useLayoutEffect, useRef, useState, useMemo } from 'preact/hooks'
import { ask, forget, listen, tell, type Trace } from './bridge.ts'
import type { Problem } from './health.ts'
import { keptNow, onKept, type Kept as Others } from './others.ts'
import { able } from './pages.ts'
import type { Ability, RequestName } from './requests.ts'
import { why } from './text.ts'
import type { Pc, Program, Status, Tasks } from './types.ts'

export type Sample = { at: number; load: number }
export type Notice = { id: number; text: string; tone: 'busy' | 'done' | 'failed' }
export type Question = {
  title: string
  text: string
  yes: string
  danger?: boolean
  /** What the page shows does not matter for it: it is asked at once, also while the board says nothing. */
  apart?: boolean
  /** More, under the text. */
  list?: string[]
  answer: (yes: boolean) => void
}
type State = {
  pc: Pc
  status: Status | null
  /** The pages and requests the board last said it has, in one line each; they stay while the link is down. */
  pages: string | undefined
  can: string | undefined
  /** The processor's load of the last minutes. */
  load: Sample[]
  /** Bytes in a second: received, sent. */
  speed: [number, number] | null
  tasks: Tasks | null
  /** Names by desktop entry and by package. */
  names: Record<string, string>
  /** What is wrong now, and how many updates wait; undefined until the board has said it. */
  problems: Problem[] | undefined
  waiting: number | undefined
  notice: Notice | null
  /** How many slow answers are waited for. */
  slow: number
  question: Question | null
}

const KEPT = 60
const NOTHING: Pc = {
  link: 'connecting', why: '', down: '', strip: null, sound: false, smooth: false, recording: null, held: false, seen: false,
  board: { id: '', name: '' }, boards: [], adding: '', waking: [],
}
let state: State = {
  pc: NOTHING, status: null, pages: undefined, can: undefined, load: [], speed: null, tasks: null, names: {}, problems: undefined, waiting: undefined, notice: null, slow: 0, question: null,
}
let statusAt = 0
const changed = new Set<() => void>()

function set(part: Partial<State>): void {
  state = { ...state, ...part }
  for (const one of changed) one()
}

export function useBoard<T>(pick: (state: State) => T): T {
  const [, draw] = useState(0)
  const value = pick(state)
  const drawn = useRef({ pick, value })
  drawn.current = { pick, value }
  useLayoutEffect(() => {
    const look = () => {
      let same = false
      try {
        same = Object.is(drawn.current.pick(state), drawn.current.value)
      } catch {
        // Drawing throws it again, where the page's guard catches it.
      }
      if (!same) draw((n) => n + 1)
    }
    changed.add(look)
    // Something may have been said since it was drawn.
    look()
    return () => {
      changed.delete(look)
    }
  }, [])
  return value
}

/** What is known now, outside of a page. */
export const known = (): Readonly<State> => state

export const useConnected = () => useBoard((s) => s.pc.down === null)

export function heard(what: string, data: unknown, now = Date.now()): void {
  if (what === 'pc') {
    const pc = data as Pc
    // Another board, or files that came to this one.
    if (pc.down !== null || pc.board?.id !== state.pc.board?.id || pc.strip?.tone !== state.pc.strip?.tone) forgetAnswers()
    if (pc.down !== null && state.pc.down === null) {
      // What it said is old now; the next one starts anew.
      set({ pc, status: null, load: [], speed: null })
      forget()
    } else set({ pc })
  } else if (what === 'status') {
    const status = data as Status
    const before = state.status
    // An installation goes on long after it was answered.
    if (status.job?.state !== before?.job?.state) forgetAnswers()
    const part: Partial<State> = { status, pages: status.pages?.join(' '), can: status.can?.join(' ') }
    if (before) {
      const [all, idle] = [status.cpu[0] - before.cpu[0], status.cpu[1] - before.cpu[1]]
      if (all > 0) part.load = [...state.load, { at: now, load: 1 - idle / all }].slice(-KEPT)
      // By the board's clock: the news come through the tunnel now sooner, now later.
      const seconds = (status.at != null && before.at != null ? status.at - before.at : now - statusAt) / 1000
      const rate = (i: 0 | 1) => Math.max(0, status.net[i] - before.net[i]) / seconds
      if (seconds > 0.5) part.speed = [rate(0), rate(1)]
    }
    statusAt = now
    set(part)
  } else if (what === 'tasks') set({ tasks: data as Tasks })
  // Whatever was pressed may have changed something, and more than its own page shows.
  else if (what === 'trace' && !(data as Trace).what.startsWith('pc.')) forgetAnswers()
}

export function start(): void {
  listen((what, data) => heard(what, data))
  tell('ready')
}

export async function loadTasks(): Promise<void> {
  set({ tasks: await ask<Tasks>('tasks.get', {}, false) })
}

export function watched(part: Pick<State, 'problems' | 'waiting'>): void {
  set(part)
}

export function learn(names: Record<string, string>): void {
  set({ names: { ...state.names, ...names } })
}

export function learnPrograms(programs: Program[]): void {
  learn(Object.fromEntries(programs.flatMap((p) => [[p.id, p.name], ...(p.package ? [[p.package, p.name]] : [])])))
}

let notices = 0
export function say(text: string, tone: Notice['tone'] = 'done'): void {
  const id = ++notices
  set({ notice: { id, text, tone } })
  if (tone === 'done') setTimeout(() => state.notice?.id === id && set({ notice: null }), 5000)
}
export const unsay = () => set({ notice: null })

/** Asks before something that cannot be taken back; what is dangerous is not asked over an old answer. */
export async function confirm(question: Omit<Question, 'answer'>): Promise<boolean> {
  if (question.danger && !question.apart && old.size) {
    const end = await attempt(settled())
    // What was pressed stood on the old page.
    if (end === 'changed') say('Bilgiler şimdi yenilendi. Listeye bakıp yeniden deneyin.', 'failed')
    if (end !== 'same') return false
  }
  state.question?.answer(false)
  return new Promise((resolve) => {
    set({
      question: {
        ...question,
        answer: (yes) => {
          set({ question: null })
          resolve(yes)
        },
      },
    })
  })
}

/** An answer that takes longer than this is seen to be waited for. */
const SOON = 400

/** Does it and says how it went; `undefined` when it was refused. */
export async function attempt<T>(work: Promise<T>, done?: string): Promise<T | undefined> {
  let slow = 0
  const timer = setTimeout(() => {
    slow = 1
    set({ slow: state.slow + slow })
  }, SOON)
  try {
    const value = await work
    if (done) say(done)
    return value
  } catch (error) {
    say(why(error), 'failed')
    return undefined
  } finally {
    clearTimeout(timer)
    if (slow) set({ slow: state.slow - slow })
  }
}

/** What is known of the other boards. */
export function useKept(): Others {
  const [kept, setKept] = useState(keptNow)
  useEffect(() => onKept(() => setKept(keptNow())), [])
  return kept
}

/** Whether the board answers a request: the buttons of the others are left out. */
export function useCan(): (request: Ability) => boolean {
  const said = useBoard((s) => s.can)
  return useMemo(() => {
    const known = said === undefined ? undefined : new Set(said.split(' '))
    return (request: Ability) => able(known, request)
  }, [said])
}

/** One question, never twice at the same time. `now` while it is open asks once more after its answer, which is too old
    by then and not told; it gives the answer that is told, or nothing when it was stopped. */
export function questions<A>(question: () => Promise<A>, told: (answer: A) => void): { now: () => Promise<A | undefined>; tick: () => void; stop: () => void } {
  const waiting: ((answer?: A) => void)[] = []
  const pass = (answer?: A) => {
    for (const one of waiting.splice(0)) one(answer)
  }
  let open = false
  let due = false
  let stopped = false
  const run = async () => {
    open = true
    do {
      due = false
      const answer = await question()
      if (!due && !stopped) {
        told(answer)
        pass(answer)
      }
    } while (due && !stopped)
    open = false
  }
  return {
    now: () => new Promise((resolve) => {
      waiting.push(resolve)
      if (open) due = true
      else void run()
    }),
    tick: () => {
      if (!open) void run()
    },
    stop: () => {
      stopped = true
      pass()
    },
  }
}

/** An answer and when it came. */
export type Kept<T> = { data: T; at: number }
/** The last answers, while the connection stands: a page that was open before shows them until the new ones are there. */
const answers = new Map<string, Kept<unknown>>()
const MOST = 40
/** What is written back as it was read, and what may be large. */
const ONCE = new Set<RequestName>(['files.text', 'files.rights', 'files.read', 'files.find'])
/** Grows when they are forgotten: what was asked before that is not kept. */
let age = 0

export function forgetAnswers(): void {
  answers.clear()
  age += 1
}

export const recall = <T>(key: string) => answers.get(key) as Kept<T> | undefined

/** Gives what keeps the answer to a question that is asked now. */
export function keeping(what: RequestName, key: string): (answer: Kept<unknown>) => void {
  const asked = age
  return (answer) => {
    if (asked !== age || ONCE.has(what)) return
    answers.delete(key)
    answers.set(key, answer)
    const [first] = answers.keys()
    if (answers.size > MOST && first !== undefined) answers.delete(first)
  }
}

/** How an old answer ended: the new one is the same, another, or never came to this page. */
export type End = 'same' | 'changed' | 'gone'
/** The questions whose old answers are on the page. */
const old = new Set<object>()
const settling: { end: End; tell: (end: End) => void }[] = []
/** These take long, and nothing is destroyed by what they say. */
const ASIDE = new Set<RequestName>(['disks.usage', 'packages.store', 'packages.updates'])

/** Marks that an old answer is shown; what it gives takes the mark away. */
export function shownOld(what: RequestName): (end: End) => void {
  const mark = {}
  if (!ASIDE.has(what)) old.add(mark)
  return (end) => {
    if (!old.delete(mark)) return
    for (const one of settling) if (one.end !== 'gone' && end !== 'same') one.end = end
    if (old.size && end !== 'gone') return
    for (const one of settling.splice(0)) one.tell(one.end)
  }
}

/** Waits until everything on the page is new, and says how that ended. */
const settled = () => new Promise<End>((tell) => settling.push({ end: 'same', tell }))

/** Nobody sees the window: it is small or away. */
export const unseen = () => document.visibilityState === 'hidden'

export type Asked<T> = { data: T | undefined; error: string; busy: boolean; again: () => Promise<T | undefined>; at: number }

type Got<T> = { key: string; data?: T; error: string; at: number }

/** Asks when the page opens, when `what` changes and when the board is back. */
export function useAsk<T>(what: RequestName, given: object = {}, options: { skip?: boolean; every?: number; aside?: boolean } = {}): Asked<T> {
  const connected = useConnected()
  const key = JSON.stringify([what, given])
  const [got, setGot] = useState<Got<T>>({ key: '', error: '', at: 0 })
  const [busy, setBusy] = useState(false)
  // `aside`: nothing on the page is done by what it says.
  const { skip = false, every, aside = false } = options
  // What it was when the page asked: a change made since then does not empty the page.
  const held = useMemo(() => (skip ? undefined : recall<T>(key)), [key, skip, connected])
  const own = got.key === key
  const shown: Got<T> | undefined = own ? got : held && { ...held, key, error: '' }
  const last = useRef(shown)
  last.current = shown
  const asking = useRef<() => Promise<T | undefined>>(undefined)
  useEffect(() => {
    if (skip || !connected) return
    const [name, details] = JSON.parse(key) as [RequestName, object]
    let fresh: ((end: End) => void) | undefined
    const mark = () => {
      if (!aside && last.current?.data !== undefined) fresh ??= shownOld(name)
    }
    const done = (end: End) => {
      fresh?.(end)
      fresh = undefined
    }
    mark()
    const question = (): Promise<Got<T>> => {
      const keep = keeping(name, key)
      return ask<T>(name, details, false).then((data) => {
        const at = Date.now()
        keep({ data, at })
        return { key, data, error: '', at }
      }, (error: unknown) => ({ key, error: why(error), at: 0 }))
    }
    const all = questions(question, (next) => {
      setBusy(false)
      // The same again draws nothing.
      const before = last.current
      const same = before?.error === next.error && JSON.stringify(before.data) === JSON.stringify(next.data)
      setGot(same ? before : next)
      // After it was drawn.
      setTimeout(() => done(next.error ? 'gone' : same ? 'same' : 'changed'))
    })
    asking.current = () => {
      setBusy(true)
      return all.now().then((next) => next?.data)
    }
    void asking.current()
    let when = performance.now()
    const look = () => {
      if (unseen() || !every || performance.now() - when < every * 0.9) return
      when = performance.now()
      all.tick()
    }
    // Back from being small: what is due by now is old.
    const back = () => {
      if (!unseen() && every && performance.now() - when > every * 1.5) mark()
      look()
    }
    const timer = every ? setInterval(look, every) : undefined
    document.addEventListener('visibilitychange', back)
    return () => {
      asking.current = undefined
      all.stop()
      done('gone')
      clearInterval(timer)
      document.removeEventListener('visibilitychange', back)
    }
  }, [key, skip, connected, every, aside])
  const again = useCallback(async () => {
    if (asking.current) return asking.current()
    // Nothing can be asked: a switch that was pressed goes back to what the board last said.
    setGot((now) => ({ ...now }))
    return undefined
  }, [])
  return { data: shown?.data, error: shown?.error ?? '', busy, again, at: shown?.at ?? 0 }
}
