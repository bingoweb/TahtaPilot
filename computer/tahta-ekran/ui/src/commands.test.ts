import { describe, expect, it } from 'vitest'
import { address, find, places, plain, site } from './commands.ts'
import { able, AREAS, areasFor, PAGES } from './pages.ts'

const everything = Object.keys(PAGES)
const all = places(() => undefined, everything)
const first = (typed: string) => find(all, typed)[0]?.title

describe('finding by name', () => {
  it('knows every page, and every page is in one area', () => {
    const listed = AREAS.flatMap((a) => a.pages)
    expect(listed.toSorted()).toEqual(Object.keys(PAGES).toSorted())
    for (const page of listed) expect(first(PAGES[page].title)).toBe(PAGES[page].title)
  })

  it('leaves out the pages a board does not have, and the areas left empty', () => {
    const said = ['overview', 'files', 'timers']
    expect(areasFor(said).map((a) => [a.label, a.pages])).toEqual([['Genel', ['overview', 'boards']], ['Dosyalar', ['files']], ['Görevler', ['timers']]])
    expect(areasFor(everything)).toEqual(AREAS)
    const titles = places(() => undefined, said).map((c) => c.title)
    expect(titles).toContain(PAGES.files.title)
    expect(titles).not.toContain(PAGES.web.title)
    expect(titles).not.toContain('Gece temizliği')
  })

  it('shows nothing of Windows on a board that does not say what it has', () => {
    const titles = places(() => undefined, undefined, (request) => able(undefined, request)).map((c) => c.title)
    for (const not of ['Windows ayrıntıları', 'Dosya uzantılarını göster', 'Ders saatlerinde yeniden başlamasın', 'Güncellemelere ara ver']) expect(titles).not.toContain(not)
    for (const there of ['İleri ayarlar', 'USB bellek izni', 'Tarayıcılar']) expect(titles).toContain(there)
    expect(able(new Set(['advanced.hours']), 'advanced.hours')).toBe(true)
    expect(able(new Set(['advanced.hours']), 'advanced.usb')).toBe(false)
  })

  it('offers no thing the board cannot do', () => {
    const titles = places(() => undefined, undefined, (request) => request !== 'users.password').map((c) => c.title)
    expect(titles).not.toContain('Parola değiştir')
    expect(titles).toContain('Yeni hesap aç')
  })

  it('finds what people call it, without Turkish letters too', () => {
    expect(first('wifi')).toBe('Kablosuz ağa bağlan')
    expect(first('sifre')).toBe('Parola değiştir')
    expect(first('parlaklik')).toBe('Parlaklık')
    expect(first('ISIK')).toBe('Gece ışığı')
    expect(first('flash yasakla')).toBe('USB bellek izni')
    expect(first('guc dugmesi')).toBe('Güç düğmesine basılınca')
    expect(first('usb cikar')).toBe('USB belleği çıkar')
    expect(find(all, 'qqq')).toEqual([])
  })

  it('opens the page the thing is on', () => {
    let page = ''
    find(places((p) => { page = p }), 'duvar kagidi')[0]?.run()
    expect(page).toBe('look')
  })
})

it('takes nothing into the terminal that would run there', () => {
  expect(plain(' df -h\u000f\u001b\r\u0003 ')).toBe('df -h')
})

describe('an address', () => {
  it('is made whole', () => {
    expect(address(' eba.gov.tr ')).toBe('https://eba.gov.tr')
    expect(address('http://a.com/b?c=d')).toBe('http://a.com/b?c=d')
    expect(address('192.168.1.1')).toBe('https://192.168.1.1')
    expect(address('öğretmen.com')).toBe('https://öğretmen.com')
  })

  it('is not every word', () => {
    for (const no of ['', 'ses', 'ders.pdf', 'iki kelime.com', '.com', 'file:///etc/passwd', 'a.', '12.5', 'ders.odt', 'ogretmen@okul.com']) expect(address(no), no).toBeNull()
  })
})

it('finds the site an address belongs to', () => {
  expect(site('https://www.Oyun.com/bolum?x=1')).toBe('oyun.com')
  expect(site('ders.oyun.com')).toBe('ders.oyun.com')
  expect(site('öğretmen.com')).toBe('xn--retmen-vxa24a.com')
  expect(site('oyun')).toBeNull()
})
