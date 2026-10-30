import { describe, expect, it } from 'vitest'
import { renderToStaticMarkup } from 'react-dom/server'
import { defaultTheme, strings } from '@tahtapilot/theme'
import { HandleWindow } from './HandleWindow.tsx'

describe('stage handle', () => {
  it('shows the existing 32px handle icon and one-time hint before opening', () => {
    const html = renderToStaticMarkup(<HandleWindow theme={defaultTheme} />)
    expect(html).toContain('tp-handle-hint')
    expect(html).toContain('h-handle')
    expect(html).toContain('width="100%"')
    expect(html).toContain(`aria-label="${strings.edge.open}"`)
  })
})
