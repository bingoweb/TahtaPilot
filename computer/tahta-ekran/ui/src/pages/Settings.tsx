// The sound, the screen and what they look like. What is set here happens on
// the board at once; only a new picture is asked about first.
import { useEffect, useLayoutEffect, useRef, useState } from 'preact/hooks'
import { ask } from '../bridge.ts'
import { slide } from '../level.ts'
import { Readout, Slider, Button, LivePicture, Page, Panel, Switch, Waiting } from '../parts.tsx'
import type { RequestName } from '../requests.ts'
import { attempt, confirm, say, useAsk } from '../state.ts'
import { refusal } from '../text.ts'
import type { BoardSettings, Device, PanelPart, Picture } from '../types.ts'

const TEXT: [number, string][] = [[90, 'Küçük'], [100, 'Normal'], [125, 'Büyük'], [150, 'Çok büyük']]
const WARMTH: [number, string][] = [[5500, 'Hafif'], [4500, 'Orta'], [3500, 'Belirgin']]

export function Settings() {
  const { data, error, again } = useAsk<BoardSettings>('settings.get')
  const set = async (what: RequestName, given: object) => {
    const done = await attempt(ask(what, given))
    void again()
    return done
  }
  if (!data) return <Page title="Ses ve ekran"><Waiting error={error} again={again} /></Page>
  const { sound, screen, panel } = data
  const read = (part: PanelPart) => async () => (await again())?.panel?.[part]
  return (
    <Page title="Ses ve ekran" note="Yaptığınız değişiklik tahtada hemen uygulanır" actions={<Button icon="guncelleme" onClick={again}>Yenile</Button>}>
      {!sound && <p className="y-note y-note--first">{refusal('oturum')} Ses ve görüntü ayarları oturum açılınca görünür.</p>}
      <div className="y-two">
        {sound && (
          <div className="y-stack">
            <Panel title="Hoparlör">
              <Devices kind="output" all={sound.outputs} set={set} read={async () => (await again())?.sound?.outputs} />
              {panel?.volume != null && (
                <div className="y-set">
                  <span>Ekranın kendi sesi</span>
                  <div><Level label="Ekranın kendi sesi" value={panel.volume} send={(level) => ask('panel.set', { part: 'volume', level })} read={read('volume')} /></div>
                  <small>Tahtanın kumandasındaki ses düzeyi. Ekranın hoparlöründen gelen ses, hem bundan hem yukarıdaki düzeyden etkilenir.</small>
                </div>
              )}
            </Panel>
            <Panel title="Mikrofon">
              <Devices kind="microphone" all={sound.microphones} set={set} read={async () => (await again())?.sound?.microphones} />
              <p className="y-note y-note--last">Bu ayar, tahtadaki programların sesi nasıl duyacağını belirler. Buradan mikrofon dinlenmez.</p>
            </Panel>
          </div>
        )}
        <div className="y-stack">
          <Panel title="Ekran ışığı">
            {panel ? (
              <>
                <Light part="brightness" label="Parlaklık" value={panel.brightness} read={read('brightness')} />
                {panel.contrast != null && <Light part="contrast" label="Karşıtlık" value={panel.contrast} read={read('contrast')} />}
              </>
            ) : <p className="y-note">Bu ekran, parlaklığının uzaktan değiştirilmesine yanıt vermiyor.</p>}
            {screen?.night && <Night now={screen.night} set={set} />}
          </Panel>
          {screen && (
            <Panel title="Görüntü">
              {screen.picture
                ? <PictureChoice key={`${screen.picture.mode} ${screen.picture.scale}`} now={screen.picture} again={again} />
                : <p className="y-note">{refusal('ekran-cok')}</p>}
              {screen.text != null && (
                <div className="y-set">
                  <span>Yazı boyutu</span>
                  <div>
                    <select className="y-field" value={screen.text} aria-label="Yazı boyutu" onChange={(e) => void set('screen.text', { size: Number(e.currentTarget.value) })}>
                      {TEXT.map(([size, name]) => <option key={size} value={size}>{name}</option>)}
                      {!TEXT.some(([size]) => size === screen.text) && <option value={screen.text}>%{screen.text}</option>}
                    </select>
                  </div>
                </div>
              )}
            </Panel>
          )}
        </div>
      </div>
    </Page>
  )
}

type Set = (what: RequestName, given: object) => Promise<unknown>

function Devices({ kind, all, set, read }: { kind: 'output' | 'microphone'; all: Device[] | null; set: Set; read: () => Promise<Device[] | null | undefined> }) {
  if (!all?.length) return <p className="y-note">{kind === 'output' ? 'Tahtada hoparlör bulunamadı.' : 'Tahtada mikrofon bulunamadı.'}</p>
  return (
    <ul className="y-devices">
      {all.map((d) => {
        const name = d.screen ? 'Ekranın hoparlörü' : d.name
        const change = (given: object) => set('sound.set', { kind, id: d.id, ...given })
        return (
          <li key={d.id}>
            <div className="y-devices__head">
              <label>
                <input type="radio" name={kind} checked={d.main} onChange={() => void change({ main: true })} />
                <strong>{name}</strong>
              </label>
              {d.main && <span className="y-tag is-green">Kullanılıyor</span>}
              {kind === 'output' && <Button kind="plain" icon="ses" onClick={() => void attempt(ask('sound.test', { kind, id: d.id }), 'Deneme sesi tahtada çalındı.')}>Dene</Button>}
            </div>
            <div className="y-devices__level">
              <Level label={`${name} düzeyi`} value={d.level} disabled={d.muted} send={(level) => ask('sound.set', { kind, id: d.id, level })} read={async () => (await read())?.find((now) => now.id === d.id)?.level} />
              <Switch on={!d.muted} label={d.muted ? 'Kapalı' : 'Açık'} onChange={(on) => void change({ muted: !on })} />
            </div>
          </li>
        )
      })}
    </ul>
  )
}

function Light({ part, label, value, read }: { part: PanelPart; label: string; value: number; read: Read }) {
  return (
    <div className="y-set">
      <span>{label}</span>
      {/* At nothing, some screens go black and look switched off. */}
      <div><Level label={label} value={value} min={part === 'contrast' ? 20 : 5} send={(level) => ask('panel.set', { part, level })} read={read} /></div>
    </div>
  )
}

/** What the board has now; undefined when it does not say. */
type Read = () => Promise<number | null | undefined>

/** A slider whose last place is what the board gets, however fast it moves. Once it rests it shows what the board has. */
export function Level({ label, value, min = 0, disabled = false, send, read }: { label: string; value: number; min?: number; disabled?: boolean; send: (level: number) => Promise<unknown>; read: Read }) {
  const [at, setAt] = useState(value)
  const [way] = useState(slide)
  useEffect(() => {
    if (!way.busy()) setAt(value)
  }, [value])
  const move = (level: number) => way.move(level, { had: value, send: async (to) => (await attempt(send(to).then(() => true))) !== undefined, read, show: setAt })
  return (
    <>
      <Slider min={min} value={at} disabled={disabled} label={label} text={`%${at}`} set={(to) => void move(to)} />
      <output className="y-level"><Readout value={at} digits={3} before="%" /></output>
    </>
  )
}

function Night({ now, set }: { now: { on: boolean; warmth: number }; set: Set }) {
  // The nearest name: Pardus' own program knows other steps.
  const near = WARMTH.toSorted((a, b) => Math.abs(a[0] - now.warmth) - Math.abs(b[0] - now.warmth))[0]?.[0] ?? 5500
  return (
    <div className="y-set">
      <span>Gece ışığı</span>
      <div>
        <Switch on={now.on} label={now.on ? 'Açık' : 'Kapalı'} onChange={(on) => void set('screen.night', { on, warmth: near })} />
        <select className="y-field" value={near} disabled={!now.on} aria-label="Gece ışığının gücü" onChange={(e) => void set('screen.night', { on: true, warmth: Number(e.currentTarget.value) })}>
          {WARMTH.map(([warmth, name]) => <option key={warmth} value={warmth}>{name}</option>)}
        </select>
      </div>
      <small>Renkleri sarıya yaklaştırır, gözü daha az yorar.</small>
    </div>
  )
}

const SCALES: Record<number, string> = { 1: 'Küçük (%100)', 2: 'Büyük (%200)', 3: 'Çok büyük (%300)' }

function PictureChoice({ now, again }: { now: Picture; again: () => void }) {
  const [mode, setMode] = useState(now.mode)
  const [scale, setScale] = useState(now.scale ?? 0)
  const [trial, setTrial] = useState<number | null>(null)
  const chosen = now.modes.find((m) => m.id === mode)
  const best = now.modes[0]
  const choose = (id: string) => {
    const scales = now.modes.find((m) => m.id === id)?.scales ?? []
    setMode(id)
    if (!scales.includes(scale)) setScale(scales.at(-1) ?? 1)
  }
  const apply = async () => {
    const yes = await confirm({ title: 'Yeni görüntü denensin mi?', text: 'Tahtanın görüntüsü hemen değişir. 20 saniye içinde onaylamazsanız önceki görüntü kendiliğinden geri gelir.', yes: 'Dene' })
    if (!yes) return
    const tried = await attempt(ask<{ seconds: number }>('screen.try', { mode, scale }))
    if (tried) setTrial(tried.seconds)
  }
  const end = async (keep: boolean) => {
    setTrial(null)
    await attempt(ask(keep ? 'screen.keep' : 'screen.back'), keep ? 'Yeni görüntü kaydedildi.' : 'Önceki görüntüye dönüldü.')
    again()
  }
  const late = () => {
    setTrial(null)
    say('Onaylanmadığı için önceki görüntüye dönülüyor.')
    // The board looks at its clock every few seconds.
    setTimeout(again, 7000)
  }
  const same = mode === now.mode && scale === (now.scale ?? 0)
  return (
    <>
      <div className="y-set">
        <span>Çözünürlük</span>
        <div>
          <select className="y-field" value={mode ?? ''} aria-label="Çözünürlük" onChange={(e) => choose(e.currentTarget.value)}>
            {now.mode === null && <option value="" disabled>Başka bir ayar</option>}
            {now.modes.map((m) => <option key={m.id} value={m.id}>{m.wide} × {m.high}{m === best ? ' (önerilen)' : ''}</option>)}
          </select>
        </div>
      </div>
      <div className="y-set">
        <span>Öğelerin boyutu</span>
        <div>
          <select className="y-field" value={scale} aria-label="Öğelerin boyutu" onChange={(e) => setScale(Number(e.currentTarget.value))}>
            {scale === 0 && <option value={0}>Özel</option>}
            {(chosen?.scales ?? []).map((s) => <option key={s} value={s}>{SCALES[s]}</option>)}
          </select>
          <Button kind={same ? 'quiet' : 'main'} disabled={same || !chosen} onClick={() => void apply()}>Uygula</Button>
        </div>
      </div>
      {trial !== null && <Trial seconds={trial} end={(keep) => void end(keep)} late={late} />}
    </>
  )
}

function Trial({ seconds, end, late }: { seconds: number; end: (keep: boolean) => void; late: () => void }) {
  const dialog = useRef<HTMLDialogElement>(null)
  const [left, setLeft] = useState(seconds)
  useLayoutEffect(() => dialog.current?.showModal(), [])
  useEffect(() => {
    if (left <= 0) {
      late()
      return
    }
    const timer = setTimeout(() => setLeft(left - 1), 1000)
    return () => clearTimeout(timer)
  }, [left])
  return (
    <dialog
      ref={dialog}
      className="y-dialog"
      aria-labelledby="trial"
      onCancel={(e) => {
        e.preventDefault()
        end(false)
      }}
    >
      <h2 id="trial">Yeni görüntü kalsın mı?</h2>
      <div className="y-dialog__body">
        <div className="y-dialog__picture"><LivePicture /></div>
        <p>Onaylamazsanız önceki görüntü <strong className="y-left">{left}</strong> saniye sonra geri gelir.</p>
      </div>
      <div className="y-dialog__foot">
        <Button autofocus onClick={() => end(false)}>Öncekine dön</Button>
        <Button kind="main" icon="onay" onClick={() => end(true)}>Bu görüntüyü kullan</Button>
      </div>
    </dialog>
  )
}
