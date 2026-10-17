import { expect, it } from 'vitest'
import { applyStageWindow } from './windowBehavior.ts'

it('never changes the input shape of an unrealized hidden GTK window', async () => {
  const calls: string[] = []
  let realized = false
  const win = {
    async show() { realized = true; calls.push('show') },
    async hide() { calls.push('hide') },
    async setIgnoreCursorEvents(ignore: boolean) {
      if (!realized) throw new Error('GTK window is not realized')
      calls.push(`ignore:${ignore}`)
    },
  }
  await applyStageWindow(win, false, true)
  expect(calls).toEqual(['hide'])
  await applyStageWindow(win, true, true)
  expect(calls).toEqual(['hide', 'show', 'ignore:true'])
  await applyStageWindow(win, true, false)
  expect(calls.slice(-2)).toEqual(['show', 'ignore:false'])
})
