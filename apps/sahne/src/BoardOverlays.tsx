import type { BoardState, IntentType } from '@tahtapilot/protocol'
import type { ThemePack } from '@tahtapilot/theme'

export function BoardOverlays({ state }: {
  state: BoardState
  theme: ThemePack
  now: number
  dispatch: (type: IntentType, args?: Record<string, unknown>) => void
}) {
  if (state.overlays.screen?.mode !== 'blank') return null
  return <div className="s-screen-blank" data-screen="blank" style={{ position: 'fixed', inset: 0, background: 'black', zIndex: 2147483647 }} />
}
