import { useEffect, useState, type FormEvent } from 'react'
import { Icon, Illustration } from '@tahtapilot/assets/react'
import { Credit, SchoolMark } from '@tahtapilot/scenes'
import { strings, type ThemePack } from '@tahtapilot/theme'
import { deviceKey } from '../link/deviceKey.ts'
import { entryRoute } from './entry.ts'
import { pairingStatus, redeem, type PairingResult } from './pairingApi.ts'

type Step = 'scan' | 'name' | 'waiting' | 'done'

function errorText(result: PairingResult): string | null {
  if (result.kind === 'gone') return strings.pairing.inviteGone
  if (result.kind === 'rate') return strings.pairing.rateLimited
  if (result.kind === 'network') return strings.connection.offline
  if (result.kind !== 'ok') return null
  if (result.status === 'rejected') return strings.pairing.rejected
  if (result.status === 'expired') return strings.pairing.expired
  return strings.pairing.inviteGone
}

export function Pairing({ theme, forgotten = false, onStart }: {
  theme: ThemePack
  forgotten?: boolean
  onStart: () => void
}) {
  const [step, setStep] = useState<Step>(() =>
    entryRoute(false, location.pathname) === 'redeem' ? 'name' : 'scan')
  const [name, setName] = useState('')
  const [busy, setBusy] = useState(false)
  const [pairingId, setPairingId] = useState<string | null>(null)
  const [error, setError] = useState<string | null>(null)

  function returnToScan(message: string | null) {
    history.replaceState(null, '', '/')
    setPairingId(null)
    setError(message)
    setStep('scan')
  }

  async function submit(event: FormEvent<HTMLFormElement>) {
    event.preventDefault()
    if (busy || step !== 'name' || name.length === 0) return
    setBusy(true)
    try {
      const keys = await deviceKey()
      const invite = location.pathname.slice('/e/'.length)
      const result = await redeem(invite, name, keys)
      history.replaceState(null, '', '/')
      if (result.kind !== 'ok' || result.status === 'rejected' || result.status === 'expired') {
        returnToScan(errorText(result))
      } else if (result.status === 'approved') {
        setStep('done')
      } else {
        setPairingId(result.pairingId)
        setStep('waiting')
      }
    } catch {
      returnToScan(strings.connection.offline)
    } finally {
      setBusy(false)
    }
  }

  useEffect(() => {
    if (step !== 'waiting' || pairingId === null) return
    let active = true
    let polling = false
    const timer = window.setInterval(() => {
      if (polling) return
      polling = true
      void pairingStatus(pairingId).then((result) => {
        if (!active) return
        if (result.kind !== 'ok' || result.status === 'rejected' || result.status === 'expired') {
          returnToScan(errorText(result))
        } else if (result.status === 'approved') {
          setStep('done')
        }
      }).finally(() => { polling = false })
    }, 2000)
    return () => {
      active = false
      window.clearInterval(timer)
    }
  }, [step, pairingId])

  const illustration = step === 'waiting' ? 'eslestirme-onay' : step === 'done' ? 'hosgeldin' : 'eslestirme-qr'
  const title =
    step === 'name' ? strings.pairing.nameTitle
    : step === 'waiting' ? strings.pairing.waitTitle
    : step === 'done' ? strings.pairing.doneTitle
    : strings.pairing.scanTitle
  const hint =
    step === 'waiting' ? strings.pairing.waitHint
    : step === 'done' ? strings.pairing.doneHint
    : step === 'scan' ? strings.pairing.scanHint
    : null

  return (
    <main className="tp-pairing">
      <header className="tp-pairing__header">
        <SchoolMark theme={theme} size={64} />
      </header>
      <section key={step} className="tp-pairing__content tp-scene-enter">
        {forgotten && step === 'scan' && <p className="tp-pairing__notice">{strings.pairing.forgotten}</p>}
        {error && step === 'scan' && (
          <div className="tp-pairing__error" role="alert">
            <Icon name="uyari" />
            <p>{error}</p>
          </div>
        )}
        <Illustration name={illustration} className="tp-pairing__illustration" style={{ width: 160, height: 160, maxWidth: 160 }} />
        <h1 className="tp-pairing__title">{title}</h1>
        {hint && <p className="tp-pairing__hint">{hint}</p>}
        {step === 'done' && <p className="tp-pairing__secondary">{strings.pairing.homeHint}</p>}
      </section>
      <section className="tp-pairing__bottom">
        {step === 'name' && (
          <form className="tp-pairing__form" onSubmit={(event) => { void submit(event) }}>
            <label htmlFor="tp-device-name">{strings.pairing.nameLabel}</label>
            <input
              id="tp-device-name"
              name="deviceName"
              type="text"
              value={name}
              onChange={(event) => setName(event.target.value)}
              maxLength={40}
              autoComplete="off"
            />
            <button className="k-btn k-btn--primary tp-press" type="submit" disabled={busy || name.length === 0}>
              {strings.pairing.connect}
            </button>
          </form>
        )}
        {step === 'waiting' && <div className="tp-pairing__waiting"><Icon name="yukleniyor" className="tp-spin" /></div>}
        {step === 'done' && (
          <button
            className="k-btn k-btn--primary tp-press"
            type="button"
            onClick={() => {
              localStorage.setItem('tp.paired', '1')
              history.replaceState(null, '', '/')
              onStart()
            }}
          >
            {strings.pairing.start}
          </button>
        )}
        {(step === 'scan' || step === 'done') && <Credit width={200} />}
      </section>
    </main>
  )
}
