// The way to the window and, through it, to the board: one JSON message for
// each question, the answer under the same number (ADR 0025).

import type { Of, RequestName } from './requests.ts'

type Host = { ipc?: { postMessage: (text: string) => void }; tahta?: (message: Message) => void }
type Message = { id?: number; ok?: unknown; error?: string; detail?: string; tell?: string; data?: unknown }
type Waiting = { resolve: (value: never) => void; reject: (why: Refused) => void; what: string; from: number; pressed: boolean }
/** Something that was pressed and answered, as the line at the foot of the window shows it. */
export type Trace = { what: string; error: string; took: number }

const host = globalThis as unknown as Host
const waiting = new Map<number, Waiting>()
const listeners = new Set<(tell: string, data: unknown) => void>()
let last = 0
/** The newest thing that was pressed. */
let newest: { id: number; asked: string; answer: Promise<unknown> } | undefined

export class Refused extends Error {
  constructor(readonly code: string, readonly detail = '') {
    super(code)
  }
}

/** Asks the board for something; what a page asks by itself is not `pressed`.
    The same pressed again before its answer is one request. */
export function ask<T = null>(what: RequestName, given: object = {}, pressed = true, limit?: number): Promise<T> {
  const asked = JSON.stringify([what, given])
  if (pressed && newest?.asked === asked && waiting.has(newest.id)) return newest.answer as Promise<T>
  const id = ++last
  const answer = new Promise<T>((resolve, reject) => {
    waiting.set(id, { resolve, reject, what, from: performance.now(), pressed })
    if (limit !== undefined) {
      AbortSignal.timeout(limit).addEventListener('abort', () => {
        if (waiting.delete(id)) reject(new Refused(what === 'pc.boards.who' || what === 'pc.boards.show' ? 'tahta-sorulamadi' : 'gecikti'))
      }, { once: true })
    }
    post({ id, do: what, with: given })
  })
  if (pressed) newest = { id, asked, answer }
  return answer
}

/** Sends the board something that wants no answer. */
export function push(what: RequestName, given: object): void {
  post({ do: what, with: given })
}

/** Tells the window something; there is no answer. */
export function tell(what: Of<'pc'>, given: object = {}): void {
  post({ do: `pc.${what}`, with: given })
}

export function listen(listener: (tell: string, data: unknown) => void): () => void {
  listeners.add(listener)
  return () => listeners.delete(listener)
}

/** The connection is gone, and with it every answer of the board's on its way. */
export function forget(): void {
  // The window itself still answers.
  const all = [...waiting].filter(([, one]) => !one.what.startsWith('pc.'))
  for (const [id, one] of all) {
    waiting.delete(id)
    one.reject(new Refused('kesildi'))
  }
}

export function receive(message: Message): void {
  if (message.tell) {
    for (const listener of listeners) listener(message.tell, message.data)
    return
  }
  const one = waiting.get(message.id ?? 0)
  if (!one) return
  waiting.delete(message.id ?? 0)
  const trace: Trace = { what: one.what, error: message.error ?? '', took: Math.round(performance.now() - one.from) }
  if (one.pressed) for (const listener of listeners) listener('trace', trace)
  if (message.error) one.reject(new Refused(message.error, message.detail))
  else one.resolve(message.ok as never)
}

function post(message: object): void {
  host.ipc?.postMessage(JSON.stringify(message))
}

host.tahta = receive
