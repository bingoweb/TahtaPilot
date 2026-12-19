// The way to the window and, through it, to the board: one JSON message for
// each question, the answer under the same number (ADR 0025).

type Host = { ipc?: { postMessage: (text: string) => void }; tahta?: (message: Message) => void }
type Message = { id?: number; ok?: unknown; error?: string; detail?: string; tell?: string; data?: unknown }
type Waiting = { resolve: (value: never) => void; reject: (why: Refused) => void }

const host = globalThis as unknown as Host
const waiting = new Map<number, Waiting>()
const listeners = new Set<(tell: string, data: unknown) => void>()
let last = 0

export class Refused extends Error {
  constructor(readonly code: string, readonly detail = '') {
    super(code)
  }
}

/** Asks the board for something. */
export function ask<T = null>(what: string, given: object = {}): Promise<T> {
  const id = ++last
  return new Promise<T>((resolve, reject) => {
    waiting.set(id, { resolve, reject })
    post({ id, do: what, with: given })
  })
}

/** Tells the window something; there is no answer. */
export function tell(what: string, given: object = {}): void {
  post({ do: `pc.${what}`, with: given })
}

export function listen(listener: (tell: string, data: unknown) => void): () => void {
  listeners.add(listener)
  return () => listeners.delete(listener)
}

/** The connection is gone, and with it every answer on its way. */
export function forget(): void {
  const all = [...waiting.values()]
  waiting.clear()
  for (const one of all) one.reject(new Refused('kesildi'))
}

export function receive(message: Message): void {
  if (message.tell) {
    for (const listener of listeners) listener(message.tell, message.data)
    return
  }
  const one = waiting.get(message.id ?? 0)
  if (!one) return
  waiting.delete(message.id ?? 0)
  if (message.error) one.reject(new Refused(message.error, message.detail))
  else one.resolve(message.ok as never)
}

function post(message: object): void {
  host.ipc?.postMessage(JSON.stringify(message))
}

host.tahta = receive
