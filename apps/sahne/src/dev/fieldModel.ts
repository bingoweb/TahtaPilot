import { strings } from '@tahtapilot/theme'

export const testIds = ['system', 'network', 'pdf', 'windows'] as const
export type TestId = typeof testIds[number]
export type TestState = 'pending' | 'running' | 'passed' | 'failed' | 'warning' | 'blocked'
export function webkitMedia(canPlayType: (mime: string) => string) {
  return {
    mp4: canPlayType('video/mp4; codecs="avc1.42E01E, mp4a.40.2"'),
    webm: canPlayType('video/webm; codecs="vp9"'),
    mp3: canPlayType('audio/mpeg'),
  }
}
export interface TestResult { state: TestState; code: string; at?: string; data?: unknown }
export interface FieldReport {
  version: 1
  suite: '0.8-v1'
  id: string
  createdAt: string
  purpose?: 'developer-selftest'
  tests: Record<TestId, TestResult>
}
export function createReport(id: string, at: string): FieldReport {
  return { version: 1, suite: '0.8-v1', id, createdAt: at, tests: {
    system: { state: 'pending', code: 'pending' }, network: { state: 'pending', code: 'pending' },
    pdf: { state: 'pending', code: 'pending' }, windows: { state: 'pending', code: 'pending' },
  } }
}
export function record(value: unknown): value is Record<string, unknown> {
  return value !== null && typeof value === 'object' && !Array.isArray(value)
}
export function restoreReport(raw: string | null): FieldReport | null {
  try {
    const value: unknown = JSON.parse(raw ?? 'null')
    if (!record(value) || value.version !== 1 || value.suite !== '0.8-v1' || typeof value.id !== 'string' || !/^[\w-]{1,80}$/.test(value.id) || typeof value.createdAt !== 'string' || !record(value.tests)) return null
    const out = createReport(value.id, value.createdAt)
    if (value.purpose === 'developer-selftest') out.purpose = value.purpose
    for (const id of testIds) {
      const item = value.tests[id]
      if (!record(item) || typeof item.code !== 'string') return null
      if (item.state === 'running') { out.tests[id] = { state: 'failed', code: 'interrupted' }; continue }
      if (!['pending', 'passed', 'failed', 'warning', 'blocked'].includes(String(item.state))) return null
      out.tests[id] = { state: item.state as TestState, code: item.code, data: item.data, at: typeof item.at === 'string' ? item.at : undefined }
    }
    return out
  } catch { return null }
}
export function networkDiagnosis(report: FieldReport): string | null {
  const data = report.tests.network.data
  if (!record(data) || !record(data.diagnosis) || typeof data.diagnosis.code !== 'string') return null
  const clean = (value: string) => value.replace(/[^\w-]/g, '').slice(0, 40)
  const code = clean(data.diagnosis.code)
  const primary = typeof data.diagnosis.primary === 'string' ? clean(data.diagnosis.primary) : ''
  const text = (strings.fieldTests.diagnosis as Record<string, string>)[code] ?? strings.fieldTests.diagnosis.unknown
  return `${text} (${primary ? `${code}; ${primary}` : code})`
}
export function reportMarkdown(report: FieldReport) {
  const s = strings.fieldTests
  const diagnosis = networkDiagnosis(report)
  return [
    `# ${s.title}`, '', `${s.reportId}: ${report.id}`, `${s.date}: ${report.createdAt}`, '', s.reportNotice, '',
    ...testIds.map((id) => `- ${s.tests[id]}: ${s.states[report.tests[id].state]} (${report.tests[id].code})`),
    ...(diagnosis ? [`- ${s.diagnosisLabel}: ${diagnosis}`] : []), '',
    s.reportData, '', '```json', JSON.stringify(report, null, 2), '```', '',
  ].join('\n')
}
