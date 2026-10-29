import { expect, it } from 'vitest'
import { createReport, restoreReport, reportMarkdown, webkitMedia } from './fieldModel.ts'
import { makePdfFixture } from './fixture.ts'
import { getDocument } from 'pdfjs-dist/legacy/build/pdf.mjs'

it('keeps all four tests in one report and never restores a running test as passed', () => {
  const report = createReport('test-session', '2026-10-17T00:00:00Z')
  report.tests.network = { state: 'running', code: 'running' }
  const restored = restoreReport(JSON.stringify(report))!
  expect(Object.keys(restored.tests)).toEqual(['system', 'network', 'pdf', 'windows'])
  expect(restored.tests.network.state).toBe('failed')
  expect(restored.tests.network.code).toBe('interrupted')
  const markdown = reportMarkdown(restored)
  expect(markdown).toContain('test-session')
  expect(markdown).toContain('```json')
  expect(markdown).toContain('"windows"')
  expect(restoreReport('{"version":77}')).toBeNull()
})

it('renders the automatic network verdict in Turkish and tolerates unknown codes', () => {
  const report = createReport('diag', '2026-10-26T00:00:00Z')
  report.tests.network = { state: 'blocked', code: 'requirements_not_met', data: { diagnosis: { code: 'hostname_blocked' } } }
  expect(reportMarkdown(report)).toContain('- Ağ teşhisi: MEB filtresi yalnız bu yeni alan adını engelliyor (hostname_blocked)')
  report.tests.network.data = { diagnosis: { code: 'ok_via_fallback', primary: 'hostname_blocked' } }
  expect(reportMarkdown(report)).toContain('workers.dev yedeği çalışıyor (ok_via_fallback; hostname_blocked)')
  report.tests.network.data = { diagnosis: { code: 'something_new' } }
  expect(reportMarkdown(report)).toContain('(something_new)')
  report.tests.network.data = undefined
  expect(reportMarkdown(report)).not.toContain('Ağ teşhisi')
})

it('preserves WebKit media capability results in the system report', () => {
  const report = createReport('media', '2026-10-29T00:00:00Z')
  const media = webkitMedia((mime) => mime.includes('mp4') ? 'probably' : mime.includes('webm') ? 'maybe' : '')
  report.tests.system = { state: 'passed', code: 'ok', data: { state: 'passed', media } }
  const restored = restoreReport(JSON.stringify(report))!
  expect(restored.tests.system.data).toMatchObject({ media: { mp4: 'probably', webm: 'maybe', mp3: '' } })
  expect(reportMarkdown(restored)).toContain('"media"')
})

it('ships a real self-contained 20-page PDF fixture with extractable page numbers', async () => {
  const task = getDocument({ data: makePdfFixture(), useSystemFonts: false })
  try {
    const pdf = await task.promise
    expect(pdf.numPages).toBe(20)
    const page = await pdf.getPage(20)
    const content = await page.getTextContent()
    expect(content.items.map((item) => 'str' in item ? item.str : '').join(' ')).toContain('20 / 20')
  } finally { await task.destroy() }
})
