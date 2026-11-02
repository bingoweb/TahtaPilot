import { encode } from 'uqr'
import { describe, expect, it } from 'vitest'
import { inviteLife, qrMatrix, qrVisible, APPROVAL_TIMEOUT_MS, QR_MANUAL_MS } from './qrModel.ts'

const base = { paired: false as boolean | null, sceneKind: 'idle', approval: null, manualUntil: null as number | null, dismissed: false, now: 1_000 }

describe('qrModel', () => {
  it('approval timeout matches the server pairing lifetime', () => {
    expect(APPROVAL_TIMEOUT_MS).toBe(5 * 60 * 1000)
  })

  it('paired false + idle → visible', () => {
    expect(qrVisible(base)).toBe(true)
  })

  it('paired true → hidden unless manual', () => {
    expect(qrVisible({ ...base, paired: true })).toBe(false)
    expect(qrVisible({ ...base, paired: true, manualUntil: base.now + QR_MANUAL_MS })).toBe(true)
  })

  it('approval shown → hidden', () => {
    expect(qrVisible({ ...base, approval: { pairingId: 'p', deviceName: 'Telefon' } })).toBe(false)
    expect(qrVisible({ ...base, approval: { pairingId: 'p', deviceName: 'Telefon' }, manualUntil: base.now + 10 })).toBe(false)
  })

  it('manual expires after 3 min', () => {
    const until = base.now + QR_MANUAL_MS
    expect(qrVisible({ ...base, paired: true, manualUntil: until, now: until - 1 })).toBe(true)
    expect(qrVisible({ ...base, paired: true, manualUntil: until, now: until })).toBe(false)
  })

  it('D93: closed by the teacher → hidden while unpaired', () => {
    expect(qrVisible({ ...base, dismissed: true })).toBe(false)
  })

  it('D93: handle menu reopens a closed QR', () => {
    expect(qrVisible({ ...base, dismissed: true, manualUntil: base.now + QR_MANUAL_MS })).toBe(true)
  })

  it('attention scene → hidden even if unpaired', () => {
    expect(qrVisible({ ...base, sceneKind: 'attention' })).toBe(false)
  })

  it('life is 1 at request', () => {
    expect(inviteLife(1_000, 1_000)).toBe(1)
  })

  it('life is 0.5 halfway', () => {
    expect(inviteLife(1_000, 28_500)).toBe(0.5)
  })

  it('life clamps to 0', () => {
    expect(inviteLife(1_000, 56_000)).toBe(0)
    expect(inviteLife(1_000, 91_000)).toBe(0)
    expect(inviteLife(1_000, 0)).toBe(1)
  })

  it('draws one rect per dark module of the uqr matrix', () => {
    const url = 'http://localhost/e/AbCdEfGhIjKlMnOpQrStUv'
    const dark = encode(url, { ecc: 'M', border: 2 }).data.flat().filter(Boolean).length
    expect(qrMatrix(url).cells).toHaveLength(dark)
  })
})
