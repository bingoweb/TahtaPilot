import { expect, it } from 'vitest'
import { renderToStaticMarkup } from 'react-dom/server'
import { initialState } from '@tahtapilot/core'
import { defaultTheme } from '@tahtapilot/theme'
import type { BoardState } from '@tahtapilot/protocol'
import { BoardOverlays } from './BoardOverlays.tsx'

it('renders the black screen only in blank mode', () => {
  const render = (screen: BoardState['overlays']['screen']) => {
    const state = initialState()
    return renderToStaticMarkup(<BoardOverlays state={{ ...state, overlays: { ...state.overlays, screen } }} theme={defaultTheme} now={0} dispatch={() => {}} />)
  }
  expect(render({ mode: 'blank' })).toContain('class="s-screen-blank" data-screen="blank"')
  expect(render(null)).not.toContain('s-screen-blank')
  expect(render({ mode: 'freeze', scene: { kind: 'idle' } })).not.toContain('s-screen-blank')
})
