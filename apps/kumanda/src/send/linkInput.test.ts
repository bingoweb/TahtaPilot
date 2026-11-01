import { describe, expect, it } from 'vitest'
import { normalizeUrl } from './linkInput.ts'

describe('phone web address input', () => {
  it('adds https when missing', () => {
    expect(normalizeUrl('  eba.gov.tr/kurs  ')?.href).toBe('https://eba.gov.tr/kurs')
    expect(normalizeUrl('http://example.org')?.protocol).toBe('http:')
  })

  it('rejects javascript and file schemes', () => {
    expect(normalizeUrl('javascript:alert(1)')).toBeNull()
    expect(normalizeUrl('file:///etc/passwd')).toBeNull()
    expect(normalizeUrl('ftp://example.org')).toBeNull()
    expect(normalizeUrl('not a valid host')).toBeNull()
  })

  it('rejects over 2048', () => {
    expect(normalizeUrl('https://example.org/' + 'a'.repeat(2049))).toBeNull()
  })

  it('hostname for confirm', () => {
    expect(normalizeUrl(' https://www.youtube.com/watch?v=abc ')?.hostname).toBe('www.youtube.com')
  })
})
