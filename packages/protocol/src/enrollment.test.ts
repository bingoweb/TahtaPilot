import { readFileSync } from 'node:fs'
import { join } from 'node:path'
import { expect, it } from 'vitest'
import { parseEnrollmentRequest, parseEnrollmentResponse } from './enrollment.ts'

const cases: { name: string; kind: string; valid: boolean; value: unknown }[] = JSON.parse(
  readFileSync(join(import.meta.dirname, '../../../contracts/fixtures/enrollment.json'), 'utf8'),
)

it.each(cases)('enrollment contract: $name', ({ kind, valid, value }) => {
  const result = kind === 'request' ? parseEnrollmentRequest(value) : parseEnrollmentResponse(value)
  expect(result !== null).toBe(valid)
})

it('rejects inherited enrollment fields', () => {
  const raw: unknown = Object.create({ activationCode: 'fixture', publicKey: 'A'.repeat(43), name: 'Board' }, {
    extra1: { value: true, enumerable: true }, extra2: { value: true, enumerable: true }, extra3: { value: true, enumerable: true },
  })
  expect(parseEnrollmentRequest(raw)).toBeNull()
})
