import { describe, expect, it } from 'vitest'
import { codeErrorKind, errorKind, errorView, stampDate } from './pairingView.ts'

describe('pairingView', () => {
  it('maps every error kind', () => {
    expect(errorView('gone')).toEqual({ banner: 'Kodun süresi doldu', heading: 'Yeni bir kod gerekiyor', body: 'Bu kodun süresi dolmuş. Tahtadaki yeni kodu okut.', note: 'süresi doldu!' })
    expect(errorView('expired')).toEqual({ banner: 'Onay süresi doldu', heading: 'Yeni bir kod gerekiyor', body: 'Onay süresi doldu. Tahtadaki yeni kodu okut.', note: 'süresi doldu!' })
    expect(errorView('rejected')).toEqual({ banner: 'Tahtada reddedildi', heading: 'Yeni bir kod gerekiyor', body: 'Tahtada reddedildi. Tekrar denemek için yeni kodu okut.', note: 'reddedildi' })
    expect(errorView('rate')).toEqual({ banner: 'Çok fazla deneme', heading: 'Biraz bekle', body: 'Çok fazla deneme. Bir dakika sonra tekrar dene.', note: null })
    expect(errorView('network')).toEqual({ banner: 'Bağlantı kurulamadı', heading: 'İnternet yok', body: 'İnternet yok', note: null })
  })

  it('note only for gone, expired, rejected', () => {
    expect((['gone', 'expired', 'rejected', 'rate', 'network'] as const).filter((k) => errorView(k).note !== null)).toEqual(['gone', 'expired', 'rejected'])
  })

  it('maps API answers to error kinds', () => {
    expect(errorKind({ kind: 'gone' })).toBe('gone')
    expect(errorKind({ kind: 'bad' })).toBe('gone')
    expect(errorKind({ kind: 'rate' })).toBe('rate')
    expect(errorKind({ kind: 'network' })).toBe('network')
    expect(errorKind({ kind: 'ok', pairingId: 'p', status: 'rejected' })).toBe('rejected')
    expect(errorKind({ kind: 'ok', pairingId: 'p', status: 'expired' })).toBe('expired')
  })

  it('stamp date is dd.MM', () => {
    expect(stampDate(new Date(2026, 9, 30))).toBe('30.10')
    expect(stampDate(new Date(2026, 0, 5))).toBe('05.01')
  })
})

describe('code answers', () => {
  it('ends pairing only for answers that cannot be retried', () => {
    expect(codeErrorKind({ kind: 'tooMany' })).toBe('wrongCode')
    expect(errorView('wrongCode')).toMatchObject({ banner: 'Kod üç kez yanlış yazıldı', note: 'yanlış kod' })
    expect(codeErrorKind({ kind: 'rejected' })).toBe('rejected')
    expect(codeErrorKind({ kind: 'expired' })).toBe('expired')
    expect(codeErrorKind({ kind: 'gone' })).toBe('gone')
    expect(codeErrorKind({ kind: 'bad' })).toBe('gone')
  })
})
