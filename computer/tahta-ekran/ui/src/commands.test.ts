import { describe, expect, it } from 'vitest'
import { address, find, places, plain, site } from './commands.ts'
import { AREAS, areasFor, PAGES } from './pages.ts'

const all = places(() => undefined)
const first = (typed: string) => find(all, typed)[0]?.title

describe('finding by name', () => {
  it('knows every page, and every page is in one area', () => {
    const listed = AREAS.flatMap((a) => a.pages)
    expect(listed.toSorted()).toEqual(Object.keys(PAGES).toSorted())
    for (const page of listed) expect(first(PAGES[page].title)).toBe(PAGES[page].title)
  })

  it('leaves out the pages a board does not have, and the areas left empty', () => {
    const said = ['overview', 'files', 'timers']
    expect(areasFor(said).map((a) => [a.label, a.pages])).toEqual([['Genel', ['overview']], ['Dosyalar', ['files']], ['Görevler', ['timers']]])
    expect(areasFor(undefined)).toEqual(AREAS)
    const titles = places(() => undefined, said).map((c) => c.title)
    expect(titles).toContain(PAGES.files.title)
    expect(titles).not.toContain(PAGES.web.title)
    expect(titles).not.toContain('Gece temizliği')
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
