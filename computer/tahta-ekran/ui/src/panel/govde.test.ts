import { describe, expect, it } from 'vitest'
import { BODIES, bodyOf, onLightOf } from './govde.ts'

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

  it('lights healthy on states green on oxblood while keeping its red body light', () => {
    const oxblood = bodyOf('Koruma')
    expect(oxblood.light).toEqual([0.85, 0.07, 0.04])
    expect(onLightOf(oxblood)).toEqual(bodyOf('Hoparlör').light)
  })

  it.each(BODIES.filter((body) => body.name !== 'bordo'))('keeps the light of $name for on states', (body) => {
    expect(onLightOf(body)).toEqual(body.light)
  })

  it('lets the page name the body, whatever a person typed as the title', () => {
    expect(bodyOf('Çağla', 'bordo').name).toBe('bordo')
    expect(bodyOf('Sabahat dersi', 'krem').name).toBe('krem')
  })
})
