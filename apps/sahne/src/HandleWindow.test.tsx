import { describe, expect, it } from 'vitest'
import { renderToStaticMarkup } from 'react-dom/server'
import { defaultTheme, strings } from '@tahtapilot/theme'
import { HandleWindow } from './HandleWindow.tsx'

describe('stage handle', () => {
  it('shows the aluminium handle with three grooves and the one-time hint before opening', () => {
    const html = renderToStaticMarkup(<HandleWindow theme={defaultTheme} />)
    expect(html).toContain('tp-handle-hint')
    expect(html).toContain('h-handle')
    expect(html).toContain('h-handle__grooves')
    expect(html.match(/<span><\/span>/g)?.length).toBe(3)
    expect(html).toContain(`aria-label="${strings.edge.open}"`)
  })
})
