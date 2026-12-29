import { afterEach, beforeEach, expect, it, vi } from 'vitest'
import { ask, receive } from './bridge.ts'
import { attempt, heard, known, questions } from './state.ts'
import type { Pc } from './types.ts'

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

it('gives each answer to who asked, in whatever order they come', async () => {
  const [first, second] = [ask('net.get'), ask('proc.list')]
  receive({ id: asked[1]?.id ?? 0, ok: 'iki' })
  receive({ id: asked[0]?.id ?? 0, error: 'yok', detail: 'x' })
  expect(await second).toBe('iki')
  await expect(first).rejects.toMatchObject({ code: 'yok', detail: 'x' })
})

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

it('waits for what a page asks by itself a little longer than the board does, and no more', async () => {
  const page = ask('net.auto', {}, false).catch((e: Error) => e.message)
  const pressed = ask('disks.format', { path: '/dev/sdb1' })
  const first = asked[0]?.id ?? 0
  await vi.advanceTimersByTimeAsync(69_000)
  expect(await Promise.race([page, Promise.resolve('open')])).toBe('open')
  await vi.advanceTimersByTimeAsync(2000)
  expect(await page).toBe('gecikti')
  // What comes after all is nobody's any more.
  receive({ id: first, ok: null })
  await vi.advanceTimersByTimeAsync(3_600_000)
  receive({ id: last(), ok: 'done' })
  expect(await pressed).toBe('done')
})

it('never asks a second time while the first is open', async () => {
  const told: unknown[] = []
  const page = questions(() => ask('net.get', {}, false), (answer) => told.push(answer))
  page.now()
  for (let i = 0; i < 5; i++) page.tick()
  expect(asked).toHaveLength(1)
  receive({ id: last(), ok: 1 })
  await vi.advanceTimersByTimeAsync(0)
  page.tick()
  expect(asked).toHaveLength(2)
  // Something was changed: what was asked before it is too old.
  const both = Promise.all([page.now(), page.now()])
  expect(asked).toHaveLength(2)
  receive({ id: last(), ok: 'before' })
  await vi.advanceTimersByTimeAsync(0)
  expect(asked).toHaveLength(3)
  receive({ id: last(), ok: 'after' })
  await vi.advanceTimersByTimeAsync(0)
  expect(told).toEqual([1, 'after'])
  // Who asked after a change gets what the board has now.
  expect(await both).toEqual(['after', 'after'])
  // The page is left: nothing is told or asked any more.
  const left = Promise.all([page.now(), page.now()])
  page.stop()
  expect(await left).toEqual([undefined, undefined])
  receive({ id: last(), ok: 'late' })
  await vi.advanceTimersByTimeAsync(0)
  expect(asked).toHaveLength(4)
  expect(told).toHaveLength(2)
})

it('refuses every open question of the board at once when the connection is lost', async () => {
  heard('pc', { down: null } as Pc)
  const code = (e: Error) => e.message
  const all = [ask('net.get', {}, false).catch(code), ask('users.lock', { user: 'a' }).catch(code)]
  const own = ask('pc.shot')
  const shot = last()
  heard('pc', { down: 'x' } as Pc)
  expect(await Promise.all(all)).toEqual(['kesildi', 'kesildi'])
  // The window itself still answers.
  receive({ id: shot, ok: 'a.png' })
  expect(await own).toBe('a.png')
  // Pressed again it is a new request, not the one that was lost.
  heard('pc', { down: null } as Pc)
  const count = asked.length
  void ask('users.lock', { user: 'a' })
  expect(asked).toHaveLength(count + 1)
  receive({ id: last(), ok: null })
})
