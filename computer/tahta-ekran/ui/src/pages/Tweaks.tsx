// Windows' own habits that get in the way of a lesson, one switch each. A
// switch that goes back leaves what stood there before (ADR 0056).
import { useState } from 'preact/hooks'
import { ask } from '../bridge.ts'
import { Button, Page, Panel, Switch, Waiting } from '../parts.tsx'
import { attempt, confirm, say, useAsk } from '../state.ts'
import { refusal, userName } from '../text.ts'
import type { Tweaks as Facts } from '../types.ts'

/** `own`: of the logged-in account, not of the whole board. */
type Words = { id: string; name: string; label: string; note: string; own?: true }
const LOGIN = 'Oturum yeniden açılınca kesinleşir.'
const GROUPS: { title: string; all: Words[] }[] = [
  {
    title: 'Dikkat dağıtanlar',
    all: [
      { id: 'oneriler', name: 'Öneriler', label: 'Reklamlar ve öneriler gizlensin', note: `Başlat menüsünde, kilit ekranında ve ayarlarda çıkan öneriler kapanır; Windows kendiliğinden oyun ve uygulama kurmaz. ${LOGIN}`, own: true },
      { id: 'haberler', name: 'Haberler', label: 'Görev çubuğundaki haberler kaldırılsın', note: `Haber ve hava durumu kutusu görünmez. ${LOGIN}` },
      { id: 'arama', name: 'Arama', label: 'Başlat aramasında internet sonuçları çıkmasın', note: `Arama yalnızca tahtadaki programları ve dosyaları bulur. ${LOGIN}`, own: true },
      { id: 'oyun', name: 'Oyun kaydı', label: 'Oyun kaydı kapansın', note: `Ders sırasında ekran kaydı başlatılamaz. ${LOGIN}`, own: true },
      { id: 'tuslar', name: 'Yapışkan tuşlar', label: 'Tuşa art arda basınca soru çıkmasın', note: `Shift tuşuna beş kez basınca açılan pencere artık çıkmaz. ${LOGIN}`, own: true },
    ],
  },
  {
    title: 'Güvenlik ve gizlilik',
    all: [
      { id: 'otomatik', name: 'Bellek ve disk', label: 'Bellekteki program kendiliğinden başlamasın', note: `USB bellekteki bir virüsün kendiliğinden çalışmasını önler. Bellek, Dosya Gezgini’nden açılır. ${LOGIN}`, own: true },
      { id: 'uzantilar', name: 'Dosya adları', label: 'Dosya uzantıları görünsün', note: `Belge gibi görünen zararlı bir programı ayırt etmeyi kolaylaştırır. ${LOGIN}`, own: true },
      { id: 'gizlilik', name: 'Kullanım bilgisi', label: 'Microsoft’a yalnızca zorunlu bilgi gitsin', note: 'Reklam kimliği ve etkinlik geçmişi de kapanır. Tahta yeniden başlayınca kesinleşir.' },
    ],
  },
  {
    title: 'Açılış ve kapanış',
    all: [
      { id: 'acilis', name: 'Kapanış', label: 'Kapatınca tam kapansın', note: 'Windows’un hızlı başlatması kapanır. Açılış biraz uzayabilir; ama her açılış temiz başlar. Sonraki kapanışta geçerli olur.' },
    ],
  },
]
const ALL = GROUPS.flatMap((g) => g.all)

export function Tweaks() {
  const { data, error, again } = useAsk<Facts>('tweaks.get')
  const [busy, setBusy] = useState('')
  const set = (id: string, on: boolean) => ask('tweaks.set', { id, on })
  const one = async ({ id, name }: Words, on: boolean) => {
    setBusy(id)
    await attempt(set(id, on), on ? `${name}: ayar uygulandı.` : `${name}: eski hâline döndü.`)
    setBusy('')
    again()
  }
  const left = ALL.filter((w) => data?.all.some((t) => t.id === w.id && t.on === false))
  const all = async () => {
    const yes = await confirm({ title: 'Hepsi uygulansın mı?', text: `Henüz uygulanmamış ${left.length} ayar uygulanacak. İstediğinizi sonra tek tek geri alabilirsiniz.`, yes: 'Uygula' })
    if (!yes) return
    setBusy('hepsi')
    let done = 0
    for (const { id } of left) {
      // One that is refused says why, and the rest waits.
      if (await attempt(set(id, true).then(() => true)) === undefined) break
      done++
    }
    if (done === left.length) say(data?.user ? 'Bütün ayarlar uygulandı.' : 'Bütün hesaplar için olan ayarlar uygulandı.')
    setBusy('')
    again()
  }
  const head = { title: 'Windows ayrıntıları', note: 'Windows’un dersi bölen alışkanlıkları', actions: <Button disabled={!!busy || !left.length} onClick={() => void all()}>Hepsini uygula</Button> }
  if (!data) return <Page {...head}><Waiting error={error} again={again} /></Page>
  return (
    <Page {...head}>
      <p className="y-note y-note--first">{data.user ? `“Hesap” yazan ayarlar yalnızca şu anda açık olan ${userName(data.user)} hesabı için geçerlidir. Diğerleri bütün tahtayı etkiler.` : `${refusal('oturum')} Hesaba bağlı ayarlar oturum açılınca değiştirilebilir.`}</p>
      <div className="y-narrow">
        {GROUPS.map(({ title, all: rows }) => (
          <Panel key={title} title={title}>
            {rows.map((words) => {
              const now = data.all.find((t) => t.id === words.id)
              return now && (
                <div className="y-set" key={words.id}>
                  <span>{words.name}</span>
                  <div><Switch on={now.on === true} disabled={!!busy || now.on === null} label={words.label} onChange={(on) => void one(words, on)} /></div>
                  <small>{words.own && 'Hesap: '}{words.note}</small>
                </div>
              )
            })}
          </Panel>
        ))}
      </div>
    </Page>
  )
}
