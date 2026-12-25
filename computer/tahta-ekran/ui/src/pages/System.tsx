// What the board is, its name, its clock, its language and its keyboard.
import { useEffect, useMemo, useState } from 'preact/hooks'
import { ask } from '../bridge.ts'
import { Button, Page, Panel, Switch, Waiting } from '../parts.tsx'
import type { Of } from '../requests.ts'
import { attempt, confirm, say, useAsk, useCan } from '../state.ts'
import { fold, there } from '../text.ts'
import type { Clock, System as Facts } from '../types.ts'

const LANGUAGES: Record<string, string> = { 'tr_TR.UTF-8': 'Türkçe', 'en_US.UTF-8': 'İngilizce' }
const KEYBOARDS: Record<string, string> = { tr: 'Türkçe Q', 'tr-f': 'Türkçe F', us: 'İngilizce Q' }

export function System() {
  const { data, error, again } = useAsk<Facts>('system.get', {}, { every: 10_000 })
  const can = useCan()
  const set = async (what: Of<'system'>, given: object, done: string) => {
    await attempt(ask(`system.${what}`, given), done)
    again()
  }
  return (
    <Page title="Sistem ve saat" note="Tahtanın donanımı, adı, saati, dili ve klavyesi">
      {!data ? <Waiting error={error} again={again} /> : (
        <div className="y-narrow">
          <About of={data} />
          {can('system.name') && (
            <Panel title="Tahtanın adı">
              <Name key={data.next ?? data.name} of={data.next ?? data.name} later={data.next !== undefined} waits={!!data.next} save={(name) => set('name', { name }, data.next === undefined ? `Tahtanın adı “${name}” oldu.` : `Tahta yeniden başlayınca adı “${name}” olacak.`)} />
            </Panel>
          )}
          <Time clock={data.clock} zones={data.zones} names={data.zoneNames} set={set} again={again} />
          {can('system.language') && <Panel title="Dil ve klavye">
            <div className="y-set">
              <span>Dil</span>
              <div>
                <select className="y-field" aria-label="Dil" value={data.language ?? ''} onChange={(e) => {
                  const language = e.currentTarget.value
                  void set('language', { language }, `Tahtanın dili ${LANGUAGES[language]} oldu. Sonraki girişte geçerli olur.`)
                }}>
                  {data.language && !data.languages.includes(data.language) && <option value={data.language}>{data.language}</option>}
                  {data.languages.map((l) => <option key={l} value={l}>{LANGUAGES[l]}</option>)}
                </select>
              </div>
              <small>Menüler ve programlar, tahtaya yeniden giriş yapılınca bu dilde açılır.</small>
            </div>
            <div className="y-set">
              <span>Klavye</span>
              <div>
                <select className="y-field" aria-label="Klavye" value={data.keyboard ?? ''} onChange={(e) => {
                  const keyboard = e.currentTarget.value
                  void attempt(ask<boolean>('system.keyboard', { keyboard })).then((now) => {
                    if (now !== undefined) say(now ? `Klavye ${KEYBOARDS[keyboard]} oldu.` : `Klavye, tahta yeniden başlayınca ${KEYBOARDS[keyboard]} olacak.`)
                    again()
                  })
                }}>
                  {!data.keyboard && <option value="" disabled>Seçin</option>}
                  {Object.entries(KEYBOARDS).map(([id, label]) => <option key={id} value={id}>{label}</option>)}
                </select>
              </div>
              <small>Takılı klavyede hemen, sonradan takılanda tahta yeniden başlayınca geçerli olur.</small>
            </div>
          </Panel>}
        </div>
      )}
    </Page>
  )
}

function About({ of }: { of: Facts }) {
  const facts: [string, string | null][] = [
    ['Tahta', [of.maker, of.model].filter(Boolean).join(' ') || null],
    ['Seri numarası', of.serial],
    ['İşlemci', of.processor && `${of.processor}${of.cores ? ` (${of.cores} iş parçacığı)` : ''}`],
    ['Ekran kartı', of.graphics],
    ['İşletim sistemi', of.system],
    ['Çekirdek', of.kernel],
    ['BIOS sürümü', of.firmware],
  ]
  return (
    <Panel title="Tahta bilgisi">
      <div className="y-card">
        <dl className="y-facts y-facts--first">
          {facts.map(([label, value]) => value && <div key={label}><dt>{label}</dt><dd>{value}</dd></div>)}
        </dl>
      </div>
    </Panel>
  )
}

function Name({ of, later, waits, save }: { of: string; later: boolean; waits: boolean; save: (name: string) => Promise<void> }) {
  const [name, setName] = useState(of)
  // `Tahta 3A` → `tahta-3a`
  const plain = fold(name).replaceAll(/[^a-z0-9]+/g, '-').replaceAll(/^-+|-+$/g, '').slice(0, 30).replace(/-$/, '')
  const [busy, setBusy] = useState(false)
  const fits = /[a-z]/.test(plain) && plain !== 'localhost'
  return (
    <form className="y-set" onSubmit={(e) => {
      e.preventDefault()
      setBusy(true)
      void save(plain).finally(() => setBusy(false))
    }}>
      <span>Ad</span>
      <div>
        <input className="y-field y-field--wide" value={name} maxLength={30} spellcheck={false} aria-label="Tahtanın adı" onInput={(e) => setName(e.currentTarget.value)} />
        <Button type="submit" disabled={busy || !fits || plain === of}>Kaydet</Button>
      </div>
      <small>{plain && !fits ? 'Adda en az bir harf olmalı ve “localhost” olmamalı.' : plain && plain !== name ? `“${plain}” olarak kaydedilir.` : `Ağda görünen ad. Sınıfın adı olabilir, örneğin tahta-3a.${waits ? ' Bu ad, tahta yeniden başlayınca geçerli olacak.' : later ? ' Değişiklik, tahta yeniden başlayınca geçerli olur.' : ''}`}</small>
    </form>
  )
}

function Time({ clock, zones, names, set, again }: { clock: Clock; zones: string[]; names: string[] | undefined; set: (what: Of<'system'>, given: object, done: string) => Promise<void>; again: () => void }) {
  const can = useCan()
  // How far it is from this computer's, from the moment it was said.
  const off = useMemo(() => clock.now * 1000 - Date.now(), [clock])
  const [now, setNow] = useState(Date.now)
  useEffect(() => {
    const timer = setInterval(() => setNow(Date.now()), 1000)
    return () => clearInterval(timer)
  }, [])
  const shown = there(now + off, clock.zone, clock.offset)
  const [asks, setAsks] = useState(false)
  const right = clock.auto && clock.synced
  const minutes = Math.round(Math.abs(off) / 60_000)
  const auto = async (on: boolean) => {
    const yes = on || await confirm({ title: 'Saat kendiliğinden ayarlanmasın mı?', text: 'Saat zamanla kayar. Çok kayan saat internet bağlantısını ve bu bilgisayardan erişimi bozabilir.', yes: 'Kapat', danger: true })
    if (yes) await set('auto', { on }, on ? 'Saat internetten ayarlanıyor.' : 'Saat artık kendiliğinden ayarlanmıyor.')
    else again()
  }
  return (
    <Panel title="Saat" side={<span className={`y-tag ${right ? 'is-green' : 'is-amber'}`}>{right ? 'Doğru' : clock.auto ? 'İnternetle eşitlenmedi' : 'Elle'}</span>}>
      <div className="y-set"><span>Şu anda</span><div>{shown}</div>{minutes > 0 && <small>Bu bilgisayardan {minutes} dakika {off > 0 ? 'ileri' : 'geri'}.</small>}</div>
      {can('system.auto') && <div className="y-set"><span>Ayarlama</span><div><Switch on={clock.auto} label="İnternetten kendiliğinden ayarlansın" onChange={(on) => void auto(on)} /></div></div>}
      {clock.auto && !clock.synced && can('system.sync') && (
        <div className="y-set"><span>Eşitleme</span><div><Button disabled={asks} onClick={() => { setAsks(true); void set('sync', {}, 'Saat internetten soruldu.').finally(() => setAsks(false)) }}>{asks ? 'Eşitleniyor…' : 'Şimdi eşitle'}</Button></div></div>
      )}
      {!right && can('system.clock') && (
        <div className="y-set">
          <span>Düzeltme</span>
          <div><Button onClick={() => void set('clock', { now: Math.round(Date.now() / 1000) }, 'Tahtanın saati bu bilgisayarınkiyle aynı.')}>Bu bilgisayarın saatini ver</Button></div>
          <small>Okulun ağı saat eşitlemeye izin vermiyorsa kullanın.</small>
        </div>
      )}
      {can('system.zone') && <div className="y-set">
        <span>Saat dilimi</span>
        <div>
          <select className="y-field y-field--wide" aria-label="Saat dilimi" value={clock.zone ?? ''} onChange={(e) => void set('zone', { zone: e.currentTarget.value }, 'Saat dilimi değişti.')}>
            {zones.map((z, i) => <option key={z} value={z}>{z === 'Europe/Istanbul' ? 'Türkiye (İstanbul)' : names?.[i] ?? z.replaceAll('_', ' ')}</option>)}
          </select>
        </div>
      </div>}
    </Panel>
  )
}
