import { describe, expect, it } from 'vitest'
import { bodyOf } from './govde.ts'

describe('bodyOf', () => {
  it.each([
    ['Tahtanın ekranı', 'grafit'],
    ['Sistem', 'gumus'],
    ['Sıcaklıklar', 'gumus'],
    ['12 olay', 'gumus'],
    ['Son olaylar', 'gumus'],
    ['Hızlı ayarlar', 'zeytin'],
    ['Hoparlör', 'zeytin'],
    ['Ekran ışığı', 'zeytin'],
    ['Kablolu', 'lacivert'],
    ['Çevredeki kablosuz ağlar', 'lacivert'],
    ['Bağlantı denetimi', 'lacivert'],
    ['Bluetooth', 'lacivert'],
    ['Senaryolar', 'krem'],
    ['Gece temizliği', 'krem'],
    ['Saat', 'krem'],
    ['Koruma', 'bordo'],
    ['Ekran kilidi', 'bordo'],
    ['Güç', 'bordo'],
    ['Yalnız tahtanın içinden ulaşılanlar', 'bordo'],
    ['Varsayılan programlar', 'grafit'],
  ])('%s is %s', (title, body) => expect(bodyOf(title).name).toBe(body))

  it('lets the page name the body, whatever a person typed as the title', () => {
    expect(bodyOf('Çağla', 'bordo').name).toBe('bordo')
    expect(bodyOf('Sabahat dersi', 'krem').name).toBe('krem')
  })
})
