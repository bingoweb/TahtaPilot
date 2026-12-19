// The lock, the restart and the end.
import { ask } from '../bridge.ts'
import { Button, Page, Panel } from '../parts.tsx'
import { lock, restart, unlock } from '../power.ts'
import { attempt, confirm, useBoard, useConnected } from '../state.ts'

export function Power() {
  const state = useBoard((s) => s.status?.desktop.state)
  const busy = useBoard((s) => ['starting', 'downloading', 'installing'].includes(s.status?.job?.state ?? ''))
  const connected = useConnected()
  const off = async () => {
    const yes = await confirm({ title: 'Tahta kapatılsın mı?', text: 'Kapanan tahta buradan açılamaz; açmak için tahtanın düğmesine basmak gerekir. Açık programlar kapanır, kaydedilmemiş çalışmalar kaybolur.', yes: 'Tahtayı kapat', danger: true })
    if (yes) await attempt(ask('power.off'), 'Tahta kapatılıyor.')
  }
  const now = { open: 'Oturum açık, ekran kilitli değil.', locked: 'Ekran şu anda kilitli.', out: 'Tahtada açık oturum yok.' }
  return (
    <Page title="Kilit ve güç" note="Tahtanın ekran kilidi, yeniden başlatılması ve kapatılması">
      <div className="y-narrow">
        <Panel title="Ekran kilidi">
          <ul className="y-rows">
            <li>
              <span className="y-rows__text"><strong>{state ? now[state] : 'Durum tahtadan bekleniyor.'}</strong><small>Kilitli ekranda programlar açık kalır; yalnız parolayla ya da buradan açılır.</small></span>
              {state === 'locked'
                ? <Button kind="main" icon="kilit" onClick={unlock}>Kilidi aç</Button>
                : <Button icon="kilit" disabled={state !== 'open'} onClick={lock}>Ekranı kilitle</Button>}
            </li>
          </ul>
        </Panel>
        <Panel title="Güç">
          <ul className="y-rows">
            <li>
              <span className="y-rows__text"><strong>Yeniden başlat</strong><small>Donan bir tahtayı düzeltir, güncellemeleri tamamlar. Bağlantı birkaç dakika kesilir.</small></span>
              <Button icon="sifirla" disabled={!connected || busy} onClick={() => void restart()}>Yeniden başlat</Button>
            </li>
            <li>
              <span className="y-rows__text"><strong>Kapat</strong><small>Tahta yeniden ancak kendi düğmesinden açılır.</small></span>
              <Button kind="danger" icon="guc" disabled={!connected || busy} onClick={() => void off()}>Tahtayı kapat</Button>
            </li>
          </ul>
          {busy && <p className="y-note">Tahtada bir kurulum sürüyor; bitene kadar kapatılamaz.</p>}
        </Panel>
      </div>
    </Page>
  )
}
