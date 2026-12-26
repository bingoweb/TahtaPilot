import { afterEach, beforeEach, expect, it, vi } from 'vitest'
import { ask, receive } from './bridge.ts'
import { attempt, known } from './state.ts'

type Asked = { id: number; do: string; with: object }
let asked: Asked[] = []
beforeEach(() => {
  asked = []
  vi.useFakeTimers()
  vi.stubGlobal('ipc', { postMessage: (text: string) => asked.push(JSON.parse(text) as Asked) })
})
afterEach(() => {
  vi.useRealTimers()
  vi.unstubAllGlobals()
})
const last = () => asked.at(-1)?.id ?? 0

it('sends what is pressed twice once, until it is answered', async () => {
  const both = [ask('files.new', { path: '/a' }), ask('files.new', { path: '/a' })]
  expect(asked).toHaveLength(1)
  receive({ id: last(), ok: 'Yeni klasör' })
  expect(await Promise.all(both)).toEqual(['Yeni klasör', 'Yeni klasör'])
  void ask('files.new', { path: '/a' })
  expect(asked).toHaveLength(2)
  receive({ id: last(), ok: null })
})

it('sends a switch that goes on, off and on again three times', () => {
  for (const on of [true, false, true]) void ask('net.wifi', { on })
  expect(asked.map((a) => a.with)).toEqual([{ on: true }, { on: false }, { on: true }])
  for (const { id } of asked) receive({ id, ok: null })
})

it('asks anew what a page asks by itself', () => {
  for (let i = 0; i < 2; i++) void ask('net.get', {}, false)
  expect(asked).toHaveLength(2)
  for (const { id } of asked) receive({ id, ok: null })
})

it('says that a slow answer is waited for, and no more once it is there', async () => {
  const slow = attempt(ask('printers.main', { id: 'a' }))
  const first = last()
  await vi.advanceTimersByTimeAsync(300)
  expect(known().slow).toBe(0)
  // Another is refused meanwhile: that stays to be read.
  const refused = attempt(ask('printers.main', { id: 'b' }))
  receive({ id: last(), error: 'mesgul' })
  await refused
  await vi.advanceTimersByTimeAsync(200)
  expect(known().slow).toBe(1)
  receive({ id: first, ok: null })
  await slow
  expect(known().slow).toBe(0)
  expect(known().notice).toMatchObject({ tone: 'failed' })
})
