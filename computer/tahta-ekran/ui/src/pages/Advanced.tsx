// What the board does by itself: while nobody touches it, when its button is
// pressed, when a stick is plugged in, when Windows wants to restart.
import { useState } from 'preact/hooks'
import { ask } from '../bridge.ts'
import { Button, Page, Panel, Switch, Waiting } from '../parts.tsx'
import type { Of } from '../requests.ts'
import { attempt, confirm, useAsk } from '../state.ts'
import { refusal, userName, waits } from '../text.ts'
import type { Advanced as Facts } from '../types.ts'

const TIMES = [0, 600, 1200, 1800, 2700, 3600, 7200, 14_400]
const BUTTONS: Record<string, string> = { ask: 'Ne yapılacağını sorsun', off: 'Tahta kapansın', sleep: 'Tahta uyusun', nothing: 'Hiçbir şey yapmasın', blank: 'Ekran kararsın', hibernate: 'Tahta derin uykuya geçsin' }
const HOURS = Array.from({ length: 24 }, (_, hour) => hour)
const at = (hour: number) => `${String(hour).padStart(2, '0')}.00`

export function Advanced() {
  const { data, error, again } = useAsk<Facts>('advanced.get')
  const set = async (what: Of<'advanced'>, given: object, done: string) => {
    await attempt(ask(`advanced.${what}`, given), done)
    again()
  }
  const head = { title: 'İleri ayarlar', note: 'Tahtanın kendi başına ne yapacağı', actions: <Button icon="guncelleme" onClick={again}>Yenile</Button> }
  if (!data) return <Page {...head}><Waiting error={error} again={again} /></Page>
  const sleep = async (seconds: number) => {
    const yes = !seconds || await confirm({ title: 'Tahta boşta kalınca uyusun mu?', text: 'Uyuyan tahta buradan yönetilemez. Kendi düğmesinden ya da aynı ağda başka bir tahta açıksa “Tahtalar” penceresindeki “Tahtayı aç” ile uyandırılır. Gece temizliği ve sabah hazırlığı da uyurken çalışmaz.', yes: 'Uyusun', danger: true })
    if (yes) await set('sleep', { seconds }, seconds ? `Tahta ${waits(seconds)} boşta kalınca uyuyacak.` : 'Tahta kendiliğinden uyumayacak.')
    else again()
  }
  const usb = async (on: boolean) => {
    const yes = on || await confirm({ title: 'USB bellekler kapatılsın mı?', text: 'Bundan sonra takılan bellekler ve taşınabilir diskler açılmaz. Şu anda takılı olanlar, çıkarılana ya da tahta yeniden başlayana kadar çalışır. Tahtaya USB bellekle giriş yapan öğretmenler de bu yolla giremez.', yes: 'Kapat', danger: true })
    if (yes) await set('usb', { on }, on ? 'USB bellekler yeniden açılabiliyor.' : 'Bundan sonra takılan USB bellekler açılmayacak.')
    else again()
  }
  const { screen, sleep: sleeps, button, buttons, notices, stick, usb: sticks, hours } = data
  const own = data.user && `${userName(data.user)} hesabı için geçerlidir.`
  // On Pardus these belong to the account, on Windows to the whole board.
  const whose = hours ? 'Bütün hesaplar için geçerlidir.' : own
  return (
    <Page {...head}>
      {!data.user && <p className="y-note y-note--first">{refusal('oturum')} Hesaba bağlı ayarlar oturum açılınca görünür.</p>}
      <div className="y-narrow">
        {(screen !== null || sleeps !== null) && (
          <Panel title="Boşta kalınca">
            {screen !== null && <Idle label="Ekran kararsın" now={screen} set={(seconds) => void set('screen', { seconds }, seconds ? `Ekran ${waits(seconds)} boşta kalınca kararacak.` : 'Ekran kendiliğinden kararmayacak.')} note={`Karardığında programlar açık kalır. ${whose}`} />}
            {sleeps !== null && <Idle label="Tahta uyusun" now={sleeps} set={(seconds) => void sleep(seconds)} note={`Uyuyan tahta buradan yönetilemez. Uzaktan yönetmek için “Hiçbir zaman” kalsın. ${whose}`} />}
          </Panel>
        )}
        {button !== null && (
          <Panel title="Güç düğmesi">
            <div className="y-set">
              <span>Basılınca</span>
              <div>
                <select className="y-field" aria-label="Güç düğmesine basılınca" value={button} onChange={(e) => void set('button', { does: e.currentTarget.value }, 'Güç düğmesinin görevi değişti.')}>
                  {!buttons.includes(button) && <option value={button} disabled>{BUTTONS[button] ?? 'Başka bir ayar'}</option>}
                  {buttons.map((one) => <option key={one} value={one}>{BUTTONS[one]}</option>)}
                </select>
              </div>
              <small>Tahtanın kendi düğmesi. Uzun basmak her durumda tahtayı kapatır. {whose}</small>
            </div>
          </Panel>
        )}
        {(sticks !== null || stick !== null) && (
          <Panel title="USB bellekler">
            {sticks !== null && (
              <div className="y-set">
                <span>İzin</span>
                <div><Switch on={sticks} label={sticks ? 'Takılan bellek açılabilir' : 'Takılan bellek açılmaz'} onChange={(on) => void usb(on)} /></div>
                <small>Bütün hesaplar için geçerlidir. Klavye, fare, kamera ve ses aygıtları etkilenmez.</small>
              </div>
            )}
            {stick !== null && (
              <div className="y-set">
                <span>Takılınca</span>
                <div><Switch on={stick} disabled={sticks === false} label="Belleğin klasörü kendiliğinden açılsın" onChange={(on) => void set('stick', { on }, on ? 'Bellek takılınca klasörü açılacak.' : 'Bellek takılınca klasörü açılmayacak.')} /></div>
                {own && <small>{own}</small>}
              </div>
            )}
          </Panel>
        )}
        {notices !== null && (
          <Panel title="Bildirimler">
            <div className="y-set">
              <span>Bildirimler</span>
              <div><Switch on={notices} label={notices ? 'Ekranda görünür' : 'Görünmez'} onChange={(on) => void set('notices', { on }, on ? 'Bildirimler açıldı.' : 'Bildirimler kapatıldı.')} /></div>
              <small>Programların ders sırasında köşede çıkan iletileri. {own} {hours ? 'Tahtada oturum yeniden açılınca kesinleşir.' : 'Kapalıyken buradan gönderdiğiniz mesajlar da görünmeyebilir.'}</small>
            </div>
          </Panel>
        )}
        {hours && (
          <Panel title="Windows güncellemeleri">
            <Hours key={`${hours.from}-${hours.to}-${hours.auto}`} now={hours} save={(from, to) => set('hours', { from, to }, `Tahta ${at(from)} ile ${at(to)} arasında güncelleme için yeniden başlamayacak.`)} />
            <div className="y-set">
              <span>Ara verme</span>
              <div>
                {data.pause
                  ? <Button onClick={() => void set('pause', { weeks: 0 }, 'Windows yeniden güncelleme alacak.')}>Güncellemeleri sürdür</Button>
                  : [1, 2, 4].map((weeks) => <Button key={weeks} onClick={() => void set('pause', { weeks }, `Windows ${weeks} hafta güncelleme almayacak.`)}>{weeks} hafta</Button>)}
              </div>
              <small>{data.pause
                ? `Windows ${new Date(data.pause * 1000).toLocaleDateString('tr-TR', { day: 'numeric', month: 'long', year: 'numeric' })} gününe kadar güncelleme almıyor.`
                : 'Sınav haftası gibi günlerde Windows güncelleme almaz. Süre bitince kendiliğinden sürer.'}</small>
            </div>
          </Panel>
        )}
      </div>
    </Page>
  )
}

function Idle({ label, now, note, set }: { label: string; now: number; note: string; set: (seconds: number) => void }) {
  return (
    <div className="y-set">
      <span>{label}</span>
      <div>
        <select className="y-field" aria-label={label} value={now} onChange={(e) => set(Number(e.currentTarget.value))}>
          {!TIMES.includes(now) && <option value={now} disabled>{waits(now)} sonra</option>}
          {TIMES.map((seconds) => <option key={seconds} value={seconds}>{seconds ? `${waits(seconds)} sonra` : 'Hiçbir zaman'}</option>)}
        </select>
      </div>
      <small>{note}</small>
    </div>
  )
}

/** Both hours go together: one alone could be refused, or undo the other. */
function Hours({ now, save }: { now: { from: number; to: number; auto: boolean }; save: (from: number, to: number) => Promise<void> }) {
  const [from, setFrom] = useState(now.from)
  const [to, setTo] = useState(now.to)
  const [busy, setBusy] = useState(false)
  const span = (to + 24 - from) % 24
  const same = from === now.from && to === now.to && !now.auto
  const wrong = span < 1 || span > 18
  return (
    <div className="y-set">
      <span>Ders saatleri</span>
      <div>
        <Hour label="Başlangıç" now={from} set={setFrom} />
        <Hour label="Bitiş" now={to} set={setTo} />
        <Button disabled={busy || same || wrong} onClick={() => { setBusy(true); void save(from, to).finally(() => setBusy(false)) }}>Kaydet</Button>
      </div>
      <small>
        Windows bu saatler arasında güncelleme için kendiliğinden yeniden başlamaz.{' '}
        {wrong ? 'Aralık 1 ile 18 saat arasında olmalı.' : now.auto && 'Şu anda saatleri Windows kendisi seçiyor; kaydederseniz sizin seçtiğiniz saatler geçerli olur.'}
      </small>
    </div>
  )
}

function Hour({ label, now, set }: { label: string; now: number; set: (hour: number) => void }) {
  return (
    <select className="y-field" aria-label={label} value={now} onChange={(e) => set(Number(e.currentTarget.value))}>
      {HOURS.map((hour) => <option key={hour} value={hour}>{at(hour)}</option>)}
    </select>
  )
}
