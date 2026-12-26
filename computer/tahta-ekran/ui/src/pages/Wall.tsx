// Who may reach the board from the network.
import { useState } from 'preact/hooks'
import { Refused, ask } from '../bridge.ts'
import { Button, Page, Panel, State, Switch, Waiting } from '../parts.tsx'
import { confirm, say, useAsk, useCan } from '../state.ts'
import { why } from '../text.ts'
import type { Gate, Wall as Facts } from '../types.ts'

/** What a port is for, where its program's name does not say it. */
const KNOWN: Record<string, string> = {
  'tcp 22': 'Uzaktan bağlantı (SSH)', 'tcp 53': 'Ad çözme (DNS)', 'udp 53': 'Ad çözme (DNS)', 'udp 68': 'Ağdan adres alma', 'udp 546': 'Ağdan adres alma',
  'tcp 80': 'İnternet sayfası', 'tcp 443': 'İnternet sayfası', 'tcp 445': 'Dosya paylaşımı', 'tcp 139': 'Dosya paylaşımı', 'tcp 631': 'Yazdırma', 'udp 631': 'Yazdırma',
  'tcp 5380': 'Ad çözme ayar sayfası', 'udp 5353': 'Yazıcı ve aygıt bulma', 'tcp 5900': 'Ekran paylaşımı', 'tcp 3389': 'Ekran paylaşımı',
}
const docker = (g: Gate) => g.programs.includes('docker-proxy')
const key = (g: Gate) => `${g.kind} ${g.port}`
const name = (g: Gate) => KNOWN[key(g)] ?? (g.programs.join(', ') || 'Şu anda çalışmıyor')

export function Wall() {
  const { data, error, again } = useAsk<Facts>('wall.get', {}, { every: 15_000 })
  const [busy, setBusy] = useState(false)
  const can = useCan()
  // The board takes the whole list: it is read anew first, or what another computer opened would be closed.
  const set = async (on: boolean, change: (open: Gate[]) => Gate[], done: string) => {
    setBusy(true)
    const now = await again()
    if (!now) {
      say('Güvenlik duvarının ayarı okunamadı, değişiklik yapılmadı.', 'failed')
      setBusy(false)
      return
    }
    const open = change(now.rows.filter((g) => g.open))
    say('Güvenlik duvarı ayarlanıyor.', 'busy')
    try {
      const ports = (kind: Gate['kind']) => open.filter((g) => g.kind === kind).map((g) => g.port)
      await ask('wall.set', on ? { on, tcp: ports('tcp'), udp: ports('udp') } : { on })
      // Asked over the new rules: when it does not arrive, the board goes back by itself.
      if (on) await ask('wall.keep')
      say(done)
    } catch (refused) {
      const cut = refused instanceof Refused && refused.code === 'kesildi'
      say(cut ? 'Bağlantı kesildi. Onaylanmayan ayar kısa süre sonra kendiliğinden geri alınır.' : why(refused), 'failed')
    }
    setBusy(false)
    again()
  }
  if (!data) return <Page title="Güvenlik duvarı"><Waiting error={error} again={again} /></Page>
  const { on } = data
  const far = data.rows.filter((g) => g.far)
  const reached = far.filter((g) => !on || g.open || g.needed || docker(g))
  const near = data.rows.filter((g) => !g.far)
  const stopped = busy || data.trial
  const turn = async (to: boolean) => {
    const yes = await confirm(to
      ? { title: 'Güvenlik duvarı açılsın mı?', text: 'Okul ağındaki başka aygıtlar tahtaya bağlanamaz. Tahtanın interneti, yazıcılar, telefon ve bu program çalışmayı sürdürür. Tahta sunucusuna ulaşamazsa ayar kendiliğinden geri alınır.', yes: 'Aç' }
      : { title: 'Güvenlik duvarı kapatılsın mı?', text: 'Ağdaki aygıtlar, tahtada dışarıya açık bütün programlara ulaşabilir. İzin verdiğiniz kapıların listesi silinir.', yes: 'Kapat', danger: true })
    if (yes) await set(to, (open) => open, to ? 'Güvenlik duvarı açıldı.' : 'Güvenlik duvarı kapatıldı.')
    else again()
  }
  return (
    <Page title="Güvenlik duvarı" note="Ağdaki başka aygıtların tahtada ulaşabildikleri" actions={<Button icon="guncelleme" onClick={again}>Yenile</Button>}>
      <div className="y-narrow">
        <Panel title="Koruma" side={<span className={`y-tag ${on ? 'is-green' : 'is-amber'}`}>{on ? 'Açık' : 'Kapalı'}</span>}>
          {can('wall.set') ? (
            <div className="y-set">
              <span>Güvenlik duvarı</span>
              <div><Switch on={on} label="Ağdan gelen bağlantıları engelle" disabled={stopped} onChange={(to) => void turn(to)} /></div>
              <small>Yalnız dışarıdan başlatılan bağlantılar engellenir; tahtanın kendi açtıkları etkilenmez.</small>
            </div>
          ) : <p className="y-note y-note--last">{on ? 'Dışarıdan başlatılan bağlantılardan yalnız izin verilenler tahtaya ulaşır.' : 'Ağdaki aygıtlar tahtada açık olan bütün kapılara ulaşabilir.'}</p>}
          {on && data.dropped !== null && <div className="y-set"><span>Engellenen</span><div>{data.dropped.toLocaleString('tr-TR')} paket</div><small>Son ayardan ya da açılıştan bu yana.</small></div>}
        </Panel>
        <Panel title={on ? 'Kapılar ve izinler' : 'Ağa açık kapılar'} side={<span className="y-count">{reached.length} açık</span>}>
          {!far.length ? <State icon="onay" title="Ağa açık kapı yok" /> : (
            <ul className="y-rows">
              {far.map((g) => (
                <li key={key(g)}>
                  <Text of={g} />
                  {docker(g) ? <span className="y-muted">Docker yönetiyor, buradan kapanmaz</span>
                  : g.needed ? <span className="y-muted">Hep açık, tahtaya gerekli</span>
                  : on && !can('wall.set') ? <span className="y-muted">{g.open ? 'Ağdan ulaşılır' : 'Engelli'}</span>
                  : on ? <Switch on={g.open} label="Ağdan ulaşılsın" disabled={stopped} onChange={(to) => void set(true, (open) => [...open.filter((o) => key(o) !== key(g)), ...(to ? [g] : [])], `${g.port} numaralı kapı ağa ${to ? 'açıldı' : 'kapatıldı'}.`)} />
                  : <span className="y-tag is-amber">Herkes ulaşabilir</span>}
                </li>
              ))}
            </ul>
          )}
        </Panel>
        {near.length > 0 && (
          <Panel title="Yalnız tahtanın içinden ulaşılanlar" side={<span className="y-count">{near.length}</span>}>
            <ul className="y-rows">{near.map((g) => <li key={key(g)}><Text of={g} /></li>)}</ul>
          </Panel>
        )}
      </div>
    </Page>
  )
}

function Text({ of }: { of: Gate }) {
  const about = [`${of.kind.toUpperCase()} ${of.port}`, KNOWN[key(of)] && of.programs.join(', ')].filter(Boolean).join(', ')
  return <span className="y-rows__text"><strong>{name(of)}</strong><small>{about}</small></span>
}
