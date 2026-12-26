// What the board's browsers open, show and forget, for every account.
import { useState } from 'preact/hooks'
import { Icon } from '@tahtapilot/assets/preact'
import { ask } from '../bridge.ts'
import { address, site } from '../commands.ts'
import { CopyKey } from '../CopyDialog.tsx'
import { Button, Page, Panel, State, Switch, Waiting } from '../parts.tsx'
import { attempt, confirm, say, useAsk, useCan } from '../state.ts'
import type { WebRules, Web as Facts } from '../types.ts'

/** What is closed most often, with one press. */
const GROUPS: [string, string[]][] = [
  ['Sosyal ağları kapat', ['facebook.com', 'instagram.com', 'snapchat.com', 'tiktok.com', 'x.com']],
  ['Oyun sitelerini kapat', ['crazygames.com', 'friv.com', 'poki.com', 'roblox.com', 'y8.com']],
]

export function Web() {
  const { data, error, again } = useAsk<Facts>('web.get')
  const [busy, setBusy] = useState(false)
  // What was saved last, until the board says what it has: the next change builds on it.
  const [laid, setLaid] = useState<WebRules>()
  const can = useCan()
  const anew = () => {
    setLaid(undefined)
    void again()
  }
  if (!data) return <Page title="Tarayıcılar"><Waiting error={error} again={again} /></Page>
  const { browsers } = data
  const rules = laid ?? data.rules
  // The board takes the whole of the rules: they are read anew first, or what another computer changed would be undone.
  const set = async (change: (rules: WebRules) => Partial<WebRules>, done: string) => {
    setBusy(true)
    const now = (await again())?.rules
    if (!now) {
      say('Tahtadaki kurallar okunamadı, değişiklik yapılmadı.', 'failed')
      setBusy(false)
      return false
    }
    const next = { ...now, ...change(now) }
    const went = await attempt(ask('web.set', next), done)
    if (went === undefined) anew()
    else {
      setLaid(next)
      void again().then((now) => now && setLaid(undefined))
    }
    setBusy(false)
    return went !== undefined
  }
  const close = (sites: string[]) => {
    return set((now) => ({ blocked: [...new Set([...now.blocked, ...sites])].toSorted() }), sites.length === 1 ? `${sites[0]} tahtada kapatıldı.` : 'Siteler tahtada kapatıldı.')
  }
  const forget = async (on: boolean) => {
    const yes = !on || await confirm({
      title: 'Tarayıcı kapanınca temizlensin mi?',
      text: `Tarayıcı kapatıldığında geçmiş silinir ve sitelerde açık kalan hesaplardan çıkılır. ${browsers.includes('Microsoft Edge') ? 'Chrome’un ve Edge’in' : 'Chrome’un'} kendisine hesapla giriş yapılamaz, giriş yapılmışsa tarayıcı yeniden açılınca çıkılır. Kayıtlı parolalar silinmez, yenisi kaydedilmez.`,
      yes: 'Temizlensin',
    })
    if (yes) await set(() => ({ forget: on }), on ? 'Tarayıcılar kapanırken temizlenecek.' : 'Tarayıcılar geçmişi ve hesapları saklayacak.')
    else anew()
  }
  return (
    <Page
      title="Tarayıcılar"
      note={browsers.length ? `${new Intl.ListFormat('tr').format(browsers)}, bütün hesaplarda. Tarayıcı açıksa değişikliği yeniden açılınca uygular.` : 'Tahtada tanınan bir tarayıcı yok'}
      actions={(
        <>
          <CopyKey what="web" off={busy ? 'Değişiklik kaydediliyor' : undefined} />
          <Button icon="guncelleme" onClick={anew}>Yenile</Button>
        </>
      )}
    >
      <div className="y-stack">
        {data.kisit && <p className="y-wrong">Tahtada ETA Kısıt açık. Bu listede olmayan bir siteyi o engelliyor olabilir.</p>}
        <div className="y-two">
          <Panel title="Kapalı siteler" side={<span className="y-count">{rules.blocked.length}</span>}>
            <Add label="Kapatılacak site" hint="oyunsitesi.com" busy={busy} button="Kapat" read={site} wrong="Bu bir site adı değil." add={(name) => close([name])} />
            <div className="y-web__groups">
              {GROUPS.map(([name, sites]) => {
                const rest = sites.filter((s) => !rules.blocked.includes(s))
                return <Button key={name} icon={rest.length ? 'kilit' : 'onay'} disabled={busy || !rest.length} title={sites.join(', ')} onClick={() => void close(rest)}>{name}</Button>
              })}
            </div>
            {!rules.blocked.length ? <State icon="dunya" title="Bütün siteler açık" text="Buraya eklenen site, alt sayfalarıyla birlikte açılmaz." /> : (
              <ul className="y-rows">
                {rules.blocked.map((name) => (
                  <li key={name}>
                    <span className="y-rows__text"><strong>{name}</strong></span>
                    <Button disabled={busy} aria-label={`${name} sitesini aç`} onClick={() => void set((now) => ({ blocked: now.blocked.filter((b) => b !== name) }), `${name} yeniden açıldı.`)}>Aç</Button>
                  </li>
                ))}
              </ul>
            )}
          </Panel>
          <div className="y-stack">
            {can('web.home') && (
              <Panel title="Açılış sayfası">
                {rules.home ? (
                  <ul className="y-rows">
                    <li>
                      <Icon name="ev" size={20} />
                      <span className="y-rows__text"><strong>{rules.home}</strong><small>Tarayıcı her açıldığında bu sayfa gelir.</small></span>
                      <Button icon="cop" disabled={busy} aria-label="Açılış sayfasını kaldır" onClick={() => void set(() => ({ home: null }), 'Açılış sayfası kaldırıldı.')} />
                    </li>
                  </ul>
                ) : <Add label="Açılış sayfası" hint="eba.gov.tr" busy={busy} button="Ayarla" read={address} wrong="Bu bir web adresi değil." add={(home) => set(() => ({ home }), 'Açılış sayfası ayarlandı.')} />}
              </Panel>
            )}
            <Panel title="Hazır yer imleri" side={<span className="y-count">{rules.marks.length}</span>}>
              <Marks busy={busy} add={(mark) => set((now) => ({ marks: [...now.marks, mark] }), `“${mark.name}” yer imlerine eklendi.`)} />
              {rules.marks.length > 0 && (
                <ul className="y-rows">
                  {rules.marks.map((mark, at) => (
                    <li key={`${at} ${mark.address}`}>
                      <span className="y-rows__text"><strong>{mark.name}</strong><small>{mark.address}</small></span>
                      <Button icon="cop" disabled={busy} aria-label={`“${mark.name}” yer imini kaldır`} onClick={() => void set((now) => ({ marks: now.marks.filter((m) => JSON.stringify(m) !== JSON.stringify(mark)) }), `“${mark.name}” kaldırıldı.`)} />
                    </li>
                  ))}
                </ul>
              )}
              <p className="y-note y-note--last">Tarayıcının yer imi çubuğunda “Sınıf” klasöründe çıkarlar; tahtadan silinemezler.</p>
            </Panel>
            <Panel title="Gizlilik">
              <div className="y-set"><span>Kapanınca</span><div><Switch on={rules.forget} label="Geçmişi ve açık hesapları sil" disabled={busy} onChange={(on) => void forget(on)} /></div><small>Chrome açıkken tahta kapatılırsa Chrome o sefer temizlenmez.</small></div>
              <div className="y-set"><span>Gizli pencere</span><div><Switch on={rules.open} label="Gizli pencere açılamasın" disabled={busy} onChange={(open) => void set(() => ({ open }), open ? 'Gizli pencere kapatıldı.' : 'Gizli pencereye izin verildi.')} /></div></div>
              <div className="y-set"><span>Google araması</span><div><Switch on={rules.safe} label="Güvenli arama hep açık" disabled={busy} onChange={(safe) => void set(() => ({ safe }), safe ? 'Güvenli arama açıldı.' : 'Güvenli arama zorunlu değil.')} /></div><small>{browsers.includes('Microsoft Edge') ? 'Chrome ve Edge’de geçerlidir.' : 'Yalnız Chrome’da geçerlidir.'}</small></div>
            </Panel>
          </div>
        </div>
      </div>
    </Page>
  )
}

type AddProps = { label: string; hint: string; button: string; wrong: string; busy: boolean; read: (typed: string) => string | null; add: (value: string) => Promise<boolean> }
function Add({ label, hint, button, wrong, busy, read, add }: AddProps) {
  const [typed, setTyped] = useState('')
  const value = read(typed)
  return (
    <form className="y-web__add" onSubmit={(e) => {
      e.preventDefault()
      if (value && !busy) void add(value).then((went) => went && setTyped(''))
    }}>
      <input className="y-field" aria-label={label} placeholder={hint} value={typed} spellcheck={false} autocomplete="off" onInput={(e) => setTyped(e.currentTarget.value)} />
      <Button type="submit" kind="main" disabled={!value || busy}>{button}</Button>
      {typed.trim() && !value && <p className="y-muted">{wrong}</p>}
    </form>
  )
}

function Marks({ busy, add }: { busy: boolean; add: (mark: WebRules['marks'][number]) => Promise<boolean> }) {
  const [name, setName] = useState('')
  const [typed, setTyped] = useState('')
  const to = address(typed)
  const fits = to !== null && name.trim() !== ''
  return (
    <form className="y-web__add" onSubmit={(e) => {
      e.preventDefault()
      if (!fits || busy) return
      void add({ name: name.trim(), address: to }).then((went) => {
        if (!went) return
        setName('')
        setTyped('')
      })
    }}>
      <input className="y-field" aria-label="Yer iminin adı" placeholder="Adı" maxLength={60} value={name} onInput={(e) => setName(e.currentTarget.value)} />
      <input className="y-field" aria-label="Yer iminin adresi" placeholder="eba.gov.tr" value={typed} spellcheck={false} autocomplete="off" onInput={(e) => setTyped(e.currentTarget.value)} />
      <Button type="submit" kind="main" disabled={!fits || busy}>Ekle</Button>
      {typed.trim() && !to && <p className="y-muted">Bu bir web adresi değil.</p>}
    </form>
  )
}
