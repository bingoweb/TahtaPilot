import { expect, it } from 'vitest'
import { slide } from './level.ts'

/** A board that takes no more than 70 and refuses 13. */
function board() {
  let has = 40
  let held: PromiseWithResolvers<void> | undefined
  const sent: number[] = []
  const shown: number[] = []
  return {
    sent,
    shown,
    hold: () => { held = Promise.withResolvers() },
    go: () => held?.resolve(),
    way: {
      had: 40,
      send: async (to: number) => {
        sent.push(to)
        await held?.promise
        if (to !== 13) has = Math.min(70, to)
        return to !== 13
      },
      read: async (): Promise<number | undefined> => has,
      show: (to: number) => void shown.push(to),
    },
  }
}

it('shows what the board has once it rests, not the wish', async () => {
  const { way, shown } = board()
  const level = slide()
  await level.move(90, way)
  expect(shown).toEqual([90, 70])
  // Refused: what was set before stays, not what the page began with.
  await level.move(13, way)
  expect(shown.at(-1)).toBe(70)
  // A board that does not answer: the wish if it was taken, else what was there.
  const silent = { ...way, read: async () => undefined }
  await level.move(50, silent)
  expect(shown.at(-1)).toBe(50)
  await level.move(13, silent)
  expect(shown.at(-1)).toBe(40)
})

it('sends only the last place of a fast move', async () => {
  const { way, shown, sent, hold, go } = board()
  const level = slide()
  hold()
  const first = level.move(41, way)
  void level.move(45, way)
  void level.move(60, way)
  expect(level.busy()).toBe(true)
  go()
  await first
  expect(sent).toEqual([41, 60])
  expect(shown.at(-1)).toBe(60)
})

it('is not pulled back by an answer while it moves again', async () => {
  const { way, shown, hold, go } = board()
  const level = slide()
  const late = Promise.withResolvers<number>()
  const slow = level.move(50, { ...way, read: () => late.promise })
  await new Promise((resolve) => { setTimeout(resolve) })
  hold()
  const second = level.move(30, way)
  late.resolve(50)
  await slow
  expect(shown.at(-1)).toBe(30)
  go()
  await second
})
