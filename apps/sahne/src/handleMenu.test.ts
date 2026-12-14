import { expect, it } from 'vitest'
import { initialState } from '@tahtapilot/core'
import { extraHandleItems } from './handleMenu.ts'

it('offers show as the first item only while a screen overlay is active', () => {
  const state = initialState()
  expect(extraHandleItems(state)).toEqual([])
  for (const screen of [{ mode: 'blank' }, { mode: 'freeze', scene: { kind: 'idle' } }] as const) {
    expect(extraHandleItems({ ...state, overlays: { ...state.overlays, screen } })[0]).toEqual({
      lab: 'handle.screen-show', label: 'Ekranı aç', type: 'screen.show', args: {},
    })
  }
})
