// The wallpaper, what opens what, and the fonts that were added.
import { useEffect, useRef, useState } from 'preact/hooks'
import { Icon } from '@tahtapilot/assets/preact'
import { ask } from '../bridge.ts'
import { Button, Page, Panel, State, Waiting } from '../parts.tsx'
import type { Of } from '../requests.ts'
import { attempt, confirm, useAsk, useCan } from '../state.ts'
import type { Looks as Facts } from '../types.ts'

const KINDS: Record<string, string> = {
  web: 'İnternet sayfaları', pdf: 'PDF', slides: 'Sunular', documents: 'Yazı belgeleri', tables: 'Hesap tabloları',
  pictures: 'Resimler', videos: 'Videolar', sounds: 'Müzik ve ses', texts: 'Düz metinler', archives: 'Arşivler (zip, 7z)',
}
const STYLES: [string, string][] = [['zoom', 'Ekranı doldursun'], ['scaled', 'Tamamı görünsün'], ['stretched', 'Ekrana yayılsın'], ['centered', 'Ortada dursun']]

// Kept while other pages are open.
const seen = new Map<string, string>()
/** Three at a time: each is work for the board. */
const turns: Promise<unknown>[] = [1, 2, 3].map(() => Promise.resolve())
let next = 0
function small(path: string): Promise<string> {
  const turn = next++ % turns.length
  const got = (turns[turn] ?? Promise.resolve()).then(() => ask<string>('look.small', { path }, false))
  turns[turn] = got.catch(() => undefined)
  return got
}

export function Look() {
  const { data, error, again } = useAsk<Facts>('look.get')
  const [busy, setBusy] = useState(false)
  const can = useCan()
  if (!data) return <Page title="Görünüm"><Waiting error={error} again={again} /></Page>
  const set = async (what: Of<'look'>, given: object, done: string) => {
    setBusy(true)
    await attempt(ask(`look.${what}`, given), done)
    setBusy(false)
    again()
  }
  const { wallpaper, opens } = data
  const own = wallpaper !== null && !data.pictures.includes(wallpaper)
  // A Windows board lets no program choose these.
  const programs = can('look.open')
  const fonts = can('look.font-add')
  const nobody = data.silent
    ? <State icon="uyari" title="Tahtanın masaüstü yanıt vermiyor" text="Masaüstü yeniden başlıyor olabilir. Biraz bekleyip “Yenile”ye basın." />
    : <State icon="kullanici" title="Tahtada açık oturum yok" text="Bu ayar, oturumu açık olan hesap içindir." />
  return (
    <Page title="Görünüm" note={data.user ? `“${data.user}” hesabının ${programs ? 'duvar kâğıdı ve programları' : 'duvar kâğıdı'}` : programs ? 'Duvar kâğıdı, varsayılan programlar ve yazı tipleri' : 'Duvar kâğıdı'} actions={<Button icon="guncelleme" onClick={again}>Yenile</Button>}>
      <div className="y-stack">
        <Panel title="Duvar kâğıdı" side={opens && (
          <select className="y-field" aria-label="Yerleşim" value={data.style ?? ''} disabled={busy} onChange={(e) => void set('style', { style: e.currentTarget.value }, 'Duvar kâğıdının yerleşimi değişti.')}>
            {!STYLES.some(([id]) => id === data.style) && <option value={data.style ?? ''}>Özel</option>}
            {STYLES.map(([id, name]) => <option key={id} value={id}>{name}</option>)}
          </select>
        )}>
          {!opens ? nobody : (
            <>
              <div className="y-thumbs" role="group" aria-label="Duvar kâğıtları">
                {[...(own ? [wallpaper] : []), ...data.pictures].map((path) => (
                  <Picture key={path} path={path} now={path === wallpaper} off={busy} choose={() => void set('wallpaper', { path }, 'Duvar kâğıdı değişti.')} />
                ))}
              </div>
              <p className="y-note y-note--last">Kendi resminiz için Dosyalar sayfasında resme sağ tıklayıp “Duvar kâğıdı yap”ı seçin.</p>
            </>
          )}
        </Panel>
        {(programs || fonts) && (
        <div className="y-two">
          {programs && (
            <Panel title="Varsayılan programlar">
              {!opens ? nobody : opens.map((o) => (
                <div key={o.kind} className="y-set">
                  <span>{KINDS[o.kind] ?? o.kind}</span>
                  <div>
                    <select className="y-field" aria-label={KINDS[o.kind] ?? o.kind} value={o.now ?? ''} disabled={busy || !o.all.length} onChange={(e) => {
                      const program = o.all.find((p) => p.id === e.currentTarget.value)
                      if (program) void set('open', { kind: o.kind, id: program.id }, `${KINDS[o.kind]} artık “${program.name}” ile açılacak.`)
                    }}>
                      {!o.now && <option value="">{o.all.length ? 'Seçilmedi' : 'Uygun program yok'}</option>}
                      {o.all.map((p) => <option key={p.id} value={p.id}>{p.name}</option>)}
                    </select>
                  </div>
                </div>
              ))}
            </Panel>
          )}
          {fonts && (
            <Panel title="Eklenen yazı tipleri" side={<span className="y-count">{data.fonts.length}</span>}>
              {data.fonts.length > 0 && (
                <ul className="y-rows">
                  {data.fonts.map((f) => (
                    <li key={f.file + f.family + f.style}>
                      <span className="y-rows__text"><strong>{f.family}</strong><small>{[f.style, f.file].filter(Boolean).join(', ')}</small></span>
                      <Button kind="plain" disabled={busy} onClick={async () => {
                        const yes = await confirm({ title: `“${f.family}” kaldırılsın mı?`, text: 'Bütün hesaplardan kaldırılır. Bu yazı tipiyle hazırlanmış belgeler başka bir yazı tipiyle görünür.', yes: 'Kaldır', danger: true })
                        if (yes) await set('font-remove', { file: f.file }, `“${f.family}” kaldırıldı.`)
                      }}>Kaldır</Button>
                    </li>
                  ))}
                </ul>
              )}
              <p className="y-note y-note--last">Eklemek için TTF ya da OTF dosyasını Dosyalar sayfasından tahtaya gönderin, sonra sağ tıklayıp “Yazı tipini kur”u seçin. Yeni yazı tipi bütün hesaplarda görünür.</p>
            </Panel>
          )}
        </div>
        )}
      </div>
    </Page>
  )
}

/** Asked for once it comes into sight: the board has many. */
function Picture({ path, now, off, choose }: { path: string; now: boolean; off: boolean; choose: () => void }) {
  const [picture, setPicture] = useState(seen.get(path))
  const button = useRef<HTMLButtonElement>(null)
  useEffect(() => {
    if (picture !== undefined || !button.current) return
    const watch = new IntersectionObserver(([entry]) => {
      if (!entry?.isIntersecting) return
      watch.disconnect()
      small(path).then((got) => {
        seen.set(path, got)
        setPicture(got)
      }, () => setPicture(''))
    })
    watch.observe(button.current)
    return () => watch.disconnect()
  }, [path, picture])
  return (
    <button ref={button} type="button" className="y-thumb" aria-pressed={now} aria-label={path.slice(path.lastIndexOf('/') + 1)} disabled={off} onClick={() => !now && choose()}>
      {picture ? <img src={picture} alt="" /> : <Icon name="gorsel" size={24} />}
      {now && <span className="y-thumb__now"><Icon name="onay" size={16} /></span>}
    </button>
  )
}
