import { expect, it } from 'vitest'
import { confirm, forgetAnswers, heard, keeping, known, recall, shownOld } from './state.ts'
import type { Pc, Status } from './types.ts'

it('keeps what the board has while the link is down, until the board says it anew', () => {
  const pc = { down: null } as Pc
  const status = { cpu: [1, 1], net: [0, 0], pages: ['overview', 'tweaks'], can: ['tweaks.set'] } as unknown as Status
  heard('pc', pc)
  heard('status', status)
  heard('pc', { ...pc, down: 'x' })
  expect(known()).toMatchObject({ status: null, pages: 'overview tweaks', can: 'tweaks.set' })
  heard('status', { ...status, pages: undefined, can: undefined })
  expect(known().pages).toBeUndefined()
  expect(known().can).toBeUndefined()
})

it('divides what went over the network by the board’s own clock, not by when the news came', () => {
  heard('pc', { down: null } as Pc)
  const news = (at: number | undefined, received: number) => ({ at, cpu: [at ?? 1, 0], net: [received, 0] }) as unknown as Status
  heard('status', news(1000, 0), 0)
  // The second is held up on its way, the third comes at once after it.
  heard('status', news(4000, 3000), 5000)
  expect(known().speed).toEqual([1000, 0])
  heard('status', news(7000, 6000), 5600)
  expect(known().speed).toEqual([1000, 0])
  // An older board says no clock.
  heard('status', news(undefined, 6000), 6000)
  heard('status', news(undefined, 12_000), 9000)
  expect(known().speed).toEqual([2000, 0])
})

it('keeps an answer until something was changed or the connection is gone', () => {
  const pc = { down: null, board: { id: 'a', name: '' } } as Pc
  const keep = (key = 'k') => keeping('users.get', key)({ data: 1, at: 5 })
  const forgets = (what: string, data: unknown) => {
    keep()
    expect(recall('k')).toEqual({ data: 1, at: 5 })
    heard(what, data)
    return recall('k') === undefined
  }
  heard('pc', pc)
  expect(forgets('pc', { ...pc })).toBe(false)
  expect(forgets('pc', { ...pc, board: { id: 'b', name: '' } })).toBe(true)
  expect(forgets('pc', { ...pc, board: { id: 'b', name: '' }, strip: { tone: 'done' } })).toBe(true)
  expect(forgets('trace', { what: 'users.lock', error: '', took: 1 })).toBe(true)
  expect(forgets('trace', { what: 'pc.boards.name', error: '', took: 1 })).toBe(false)
  const status = { cpu: [1, 1], net: [0, 0] } as unknown as Status
  heard('status', status)
  expect(forgets('status', { ...status, job: { state: 'done' } })).toBe(true)
  expect(forgets('pc', { ...pc, down: 'x' })).toBe(true)
  heard('pc', pc)
})

it('does not keep what was asked before a change and came after it, nor what is written back', () => {
  const late = keeping('users.get', 'late')
  forgetAnswers()
  late({ data: 1, at: 5 })
  expect(recall('late')).toBeUndefined()
  keeping('files.text', 'text')({ data: 1, at: 5 })
  expect(recall('text')).toBeUndefined()
  for (let i = 0; i < 41; i++) keeping('users.get', String(i))({ data: i, at: 5 })
  expect([recall('0'), recall('1')]).toEqual([undefined, { data: 1, at: 5 }])
})

it('asks before a danger only over what is new', async () => {
  const rest = () => new Promise((done) => setTimeout(done))
  const question = { title: 'Silinsin mi?', text: '', yes: 'Sil', danger: true }
  const press = async (...ends: ('same' | 'changed' | 'gone')[]) => {
    const marks = ends.map(() => shownOld('proc.list'))
    const answer = confirm(question)
    await rest()
    expect(known().question).toBeNull()
    for (const [i, end] of ends.entries()) marks[i]?.(end)
    await rest()
    const asked = known().question !== null
    known().question?.answer(true)
    expect(await answer).toBe(asked)
    return asked
  }
  expect(await press('same', 'same')).toBe(true)
  // What was pressed stood on the old page; the last one must not hide it.
  expect(await press('changed', 'same')).toBe(false)
  expect(known().notice?.text).toContain('yeniden deneyin')
  // The page was left, or the board did not answer.
  expect(await press('gone')).toBe(false)
  const waits = shownOld('proc.list')
  for (const more of [{ apart: true }, { danger: false }]) {
    const answer = confirm({ ...question, ...more })
    await rest()
    known().question?.answer(true)
    expect(await answer).toBe(true)
  }
  waits('same')
  // This one takes a minute, and nothing is destroyed by it.
  shownOld('disks.usage')
  const answer = confirm(question)
  await rest()
  known().question?.answer(true)
  expect(await answer).toBe(true)
})
