import { expect, it } from 'vitest'
import { applyStageWindow, handleVisible, HANDLE_HIDE_MS } from './windowBehavior.ts'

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

it('hides the closed handle while another application is full screen', () => {
  expect(handleVisible({ fullscreen: true, open: false, hiddenUntil: 0, now: 1000 })).toBe(false)
  expect(handleVisible({ fullscreen: false, open: false, hiddenUntil: 0, now: 1000 })).toBe(true)
})

it('keeps an open menu visible even over a full-screen application', () => {
  expect(handleVisible({ fullscreen: true, open: true, hiddenUntil: 0, now: 1000 })).toBe(true)
})

it('keeps the handle hidden for the chosen time and brings it back afterwards', () => {
  const hiddenUntil = 1000 + HANDLE_HIDE_MS
  expect(handleVisible({ fullscreen: false, open: false, hiddenUntil, now: 1000 })).toBe(false)
  expect(handleVisible({ fullscreen: false, open: false, hiddenUntil, now: hiddenUntil })).toBe(true)
})
