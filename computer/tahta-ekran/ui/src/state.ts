// What the board and the window last said, for every page.
import { useCallback, useEffect, useLayoutEffect, useRef, useState, useMemo } from 'preact/hooks'
import { ask, forget, listen, tell } from './bridge.ts'
import type { Problem } from './health.ts'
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
    if (pc.down !== null && state.pc.down === null) {
      // What it said is old now; the next one starts anew.
      set({ pc, status: null, load: [], speed: null })
      forget()
    } else set({ pc })
  } else if (what === 'status') {
    const status = data as Status
    const before = state.status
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

/** Asks before something that cannot be taken back. */
export function confirm(question: Omit<Question, 'answer'>): Promise<boolean> {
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

export type Asked<T> = { data: T | undefined; error: string; busy: boolean; again: () => Promise<T | undefined> }

/** Asks when the page opens, when `what` changes and when the board is back. */
export function useAsk<T>(what: RequestName, given: object = {}, options: { skip?: boolean; every?: number } = {}): Asked<T> {
  const connected = useConnected()
  const key = JSON.stringify([what, given])
  const [got, setGot] = useState<{ key: string; data?: T; error: string }>({ key: '', error: '' })
  const [busy, setBusy] = useState(false)
  const text = useRef('')
  const asking = useRef<() => Promise<T | undefined>>(undefined)
  const { skip = false, every } = options
  useEffect(() => {
    if (skip || !connected) return
    const [name, details] = JSON.parse(key) as [RequestName, object]
    const question = (): Promise<{ key: string; data?: T; error: string }> =>
      ask<T>(name, details, false).then((data) => ({ key, data, error: '' }), (error: unknown) => ({ key, error: why(error) }))
    const all = questions(question, (next) => {
      setBusy(false)
      // The same again draws nothing.
      const now = JSON.stringify(next)
      if (now !== text.current) {
        text.current = now
        setGot(next)
      }
    })
    asking.current = () => {
      setBusy(true)
      return all.now().then((next) => next?.data)
    }
    void asking.current()
    const timer = every ? setInterval(all.tick, every) : undefined
    return () => {
      asking.current = undefined
      all.stop()
      clearInterval(timer)
    }
  }, [key, skip, connected, every])
  const again = useCallback(async () => asking.current?.(), [])
  const own = got.key === key
  return { data: own ? got.data : undefined, error: own ? got.error : '', busy, again }
}
