import { afterEach, describe, expect, it, vi } from 'vitest'
import { firstHttpUrl, normalizeUrl } from './linkInput.ts'

afterEach(() => { vi.unstubAllGlobals() })

describe('phone web address input', () => {
  it('refuses a space in the host also where the browser writes it as %20', () => {
    // Chrome does; Node's URL refuses the address by itself.
    vi.stubGlobal('URL', class { protocol = 'https:'; hostname = 'bozuk%20adres'; href = 'https://bozuk%20adres/' })
    expect(normalizeUrl('bozuk adres')).toBeNull()
  })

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

  it('firstHttpUrl finds the first valid address', () => {
    expect(firstHttpUrl('Open ftp://other.example then https://example.org/a then http://second.org'))
      .toBe('https://example.org/a')
    expect(firstHttpUrl('no link here')).toBeNull()
  })
})
