import { describe, expect, it } from 'vitest'
import { dayName, dayOf, remote, spans, timeline } from './events.ts'
import type { Happened, Past } from './types.ts'

const texts = (of: Partial<Happened>, past: Past[] = []) =>
  timeline({ rows: [], on: [], more: false, ...of }, past, { vlc: 'VLC' }, 0, 9_999_999_999).map((e) => e.text)

describe('what happened', () => {
  it('is told in sentences, the newest first', () => {
    expect(texts({
      rows: [
        { at: 10, kind: 'login', name: 'ogretmen' },
        { at: 20, kind: 'unplugged', name: null },
        { at: 30, kind: 'offline', until: 35 },
        { at: 40, kind: 'offline' },
        { at: 50, kind: 'killed', name: 'chrome', count: 2 },
      ],
    })).toEqual([
      'Bellek dolduğu için “chrome” kapatıldı',
      'Ağ bağlantısı kesildi',
      'Ağ bağlantısı 5 sn kesildi',
      'Bir USB aygıtı çıkarıldı',
      'Öğretmen oturumu açıldı',
    ])
  })

  it('names what was changed from here, and why it was not', () => {
    expect(texts({ rows: [{ at: 1, kind: 'remote', name: 'sound.set', ended: 'tamam' }] })).toEqual(['Uzaktan ses ayarı'])
    expect(texts({ rows: [{ at: 1, kind: 'remote', name: 'files.copy', ended: 'dolu' }] })).toEqual(['Uzaktan kopyalama: tamamlanamadı. Diskte yeterli yer yok.'])
    expect(remote('net.join')).toBe('kablosuz ağa bağlanma')
    expect(remote('yeni.bir-sey')).toBe('ayar değişikliği')
  })

  it('knows how the board went off', () => {
    const on: Happened['on'] = [{ from: 50, to: 60, now: true, end: null }, { from: 10, to: 20, now: false, end: null }, { from: 1, to: 5, now: false, end: 'off' }]
    expect(texts({ on })).toEqual([
      'Tahta açıldı',
      'Tahta birden kapandı: elektrik kesilmiş ya da tahta donmuş olabilir',
      'Tahta açıldı',
      'Tahta kapatıldı',
      'Tahta açıldı',
    ])
  })

  it('has the installations too', () => {
    const packages = ['vlc', 'b', 'c', 'd', 'e'].map((name) => ({ name, version: '1' }))
    const past: Past[] = [{ when: '2026-12-19 10:00:00', by: null, failed: false, did: [{ what: 'upgrade', packages }] }]
    expect(texts({}, past)).toEqual(['VLC, b, c ve 2 paket daha güncellendi'])
  })
})

it('a day begins at midnight', () => {
  const now = new Date(2026, 11, 20, 15, 30)
  const { from, to } = dayOf(1, now)
  expect([new Date(from * 1000), new Date(to * 1000)]).toEqual([new Date(2026, 11, 19), new Date(2026, 11, 20)])
  expect([dayName(0, now), dayName(1, now), dayName(2, now)]).toEqual(['Bugün', 'Dün', '18 Aralık Cuma'])
})

it('the time it was on stays within the day', () => {
  const on: Happened['on'] = [{ from: 150, to: 160, now: true, end: null }, { from: 0, to: 125, now: false, end: 'off' }, { from: 0, to: 50, now: false, end: 'off' }]
  expect(spans({ rows: [], on, more: false }, 100, 200, 175)).toEqual([{ left: 0.5, width: 0.25 }, { left: 0, width: 0.25 }])
})
