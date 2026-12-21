import { readFileSync } from 'node:fs'
import { join } from 'node:path'
import { expect, it } from 'vitest'
import { parseBoardReport } from './report.ts'

const cases: { name: string; valid: boolean; value: unknown }[] = JSON.parse(
  readFileSync(join(import.meta.dirname, '../../../contracts/fixtures/board-report.json'), 'utf8'),
)

it.each(cases)('board report contract: $name', ({ valid, value }) => {
  expect(parseBoardReport(value) !== null).toBe(valid)
})

it('rejects inherited board report fields', () => {
  const raw: unknown = Object.create(
    { platform: 'windows', version: 'dev', stage: 'settings', code: 'invalid-settings' },
    { settingsFile: { value: true, enumerable: true }, identityFile: { value: false, enumerable: true }, receiptFile: { value: false, enumerable: true }, packagedDefaults: { value: false, enumerable: true } },
  )
  expect(parseBoardReport(raw)).toBeNull()
})
