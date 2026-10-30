import { renderToStaticMarkup } from 'react-dom/server'
import { describe, expect, it } from 'vitest'
import { Bell } from './Bell.tsx'
import { Doodle } from './Doodle.tsx'
import { MarkerLine } from './MarkerLine.tsx'
import { NameLabel } from './NameLabel.tsx'
import { Paper } from './Paper.tsx'
import { clampFraction, Ruler } from './Ruler.tsx'
import { StarSticker } from './StarSticker.tsx'
import { Whiteboard } from './Whiteboard.tsx'

describe('school primitives', () => {
  it('MarkerLine has pathLength 1 and tp-marker-draw', () => {
    const html = renderToStaticMarkup(<MarkerLine d="M0 0 L10 10" color="#C8302A" width={4} viewBox="0 0 10 10" w={10} h={10} delayMs={300} />)
    expect(html).toContain('pathLength="1"')
    expect(html).toContain('class="tp-marker-draw"')
    expect(html).toContain('--tp-delay:300ms')
  })

  it('MarkerLine loop uses tp-circle-wait', () => {
    const html = renderToStaticMarkup(<MarkerLine d="M0 0" color="#C8302A" width={4} viewBox="0 0 10 10" w={10} h={10} loop />)
    expect(html).toContain('class="tp-circle-wait"')
    expect(html).not.toContain('tp-marker-draw')
  })

  it('NameLabel renders rows in order as text', () => {
    const html = renderToStaticMarkup(<NameLabel rows={[{ key: 'ADI', value: '<b>Taylan’ın telefonu</b>' }, { key: 'OKULU', value: 'Örnek İlkokulu' }]} />)
    expect(html.indexOf('ADI')).toBeLessThan(html.indexOf('OKULU'))
    expect(html).toContain('&lt;b&gt;Taylan’ın telefonu&lt;/b&gt;')
    expect(html).not.toContain('<b>')
  })

  it('Ruler clamps fraction', () => {
    expect(clampFraction(-0.5)).toBe(0)
    expect(clampFraction(1.7)).toBe(1)
    expect(clampFraction(Number.NaN)).toBe(0)
    const html = renderToStaticMarkup(<Ruler fraction={2} marks={4} label="Geçen süre" />)
    expect(html).toContain('left:100%')
    expect(html).toContain('left:20%')
    expect(html).toContain('aria-label="Geçen süre"')
  })

  it('Whiteboard sets --tp-u', () => {
    expect(renderToStaticMarkup(<Whiteboard />)).toContain('--tp-u:calc(100vh / 900)')
  })

  it('decorative svgs are aria-hidden', () => {
    for (const el of [<Bell ringing />, <Doodle kind="sun" color="#E0A21B" />, <StarSticker />, <Paper />, <Whiteboard />]) {
      const html = renderToStaticMarkup(el)
      const svgs = html.match(/<svg[^>]*>/g) ?? []
      for (const svg of svgs) expect(svg).toContain('aria-hidden="true"')
    }
    expect(renderToStaticMarkup(<Bell ringing />)).toContain('class="tp-bell"')
    expect(renderToStaticMarkup(<Bell ringing={false} />)).not.toContain('tp-bell')
  })
})
