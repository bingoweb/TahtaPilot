import { describe, expect, it } from 'vitest'
import { renderToStaticMarkup } from 'preact-render-to-string'
import { strings, type ThemePack } from '@tahtapilot/theme'
import { Credit } from './Credit.tsx'
import { SchoolMark } from './SchoolMark.tsx'

const theme: ThemePack = {
  id: 'ornek', schoolName: 'Örnek İlkokulu', shortMark: 'Öİ', attentionMessage: 'Tahtaya bakalım',
  colors: { accent: '#123456', accentInk: '#FFFFFF', surface: '#FFFFFF', ink: '#000000' },
}

describe('shared marks', () => {
  it('the signature is named for screen readers and hides its drawing', () => {
    const html = renderToStaticMarkup(<Credit width={140} />)
    expect(html).toContain(`aria-label="${strings.credit.developer}"`)
    expect(html).toContain('font-size:21px')
    expect(html).toContain(strings.credit.name)
  })

  it('a school without a logo shows its short mark under its name', () => {
    const html = renderToStaticMarkup(<SchoolMark theme={theme} size={40} />)
    expect(html).toContain('aria-label="Örnek İlkokulu"')
    expect(html).toContain('>Öİ<')
  })

  it('a school logo is an image with the school name as its text', () => {
    const html = renderToStaticMarkup(<SchoolMark theme={{ ...theme, logoUrl: '/logo.png' }} size={40} />)
    expect(html).toContain('alt="Örnek İlkokulu"')
  })
})
