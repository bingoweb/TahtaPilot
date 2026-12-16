import { useEffect, useRef, useState, type FormEvent, type ReactNode } from 'react'
import { Icon } from '@tahtapilot/assets/react'
import { Credit, Highlight, MarkerLine, NameLabel, Paper, SchoolMark, Stamp, StarSticker } from '@tahtapilot/scenes'
import { strings, type ThemePack } from '@tahtapilot/theme'
import { deviceKey } from '../link/deviceKey.ts'
import { entryRoute } from './entry.ts'
import { confirmCode, pairingStatus, redeem } from './pairingApi.ts'
import { codeErrorKind, errorKind, errorView, stampDate, type ErrorKind } from './pairingView.ts'

type Step = 'scan' | 'name' | 'waiting' | 'code' | 'done' | 'error'
const p = strings.pairing

function Title({ text, big = false }: { text: readonly [string, string] | string; big?: boolean }) {
  const cls = big ? 'k-pair__title k-pair__title--big' : 'k-pair__title'
  if (typeof text === 'string') return <h1 className={cls}>{text}</h1>
  return <h1 className={cls}>{text[0]} <Highlight>{text[1]}</Highlight></h1>
}

function Label({ name, school, tilt, children }: { name: string; school: string; tilt: number; children?: ReactNode }) {
  return (
    <div className="k-pair__label" style={{ transform: `rotate(${tilt}deg)` }}>
      <NameLabel rows={[{ key: p.labelName, value: name.trim() || p.labelEmpty }, { key: p.labelSchool, value: school }]} />
      {children}
    </div>
  )
}

const CORNERS = ['M6 60 C 5 30, 8 10, 58 6', 'M232 6 C 262 7, 284 12, 284 60', 'M284 230 C 285 262, 280 284, 232 284', 'M58 284 C 26 285, 7 280, 6 230']

// D82w: a QR-like picture (three finder corners and a few fixed modules), so the teacher recognises what to scan.
const FINDERS: [number, number][] = [[0, 0], [14, 0], [0, 14]]
const MODULES: [number, number][] = [
  [9, 1], [11, 2], [8, 3], [10, 4], [12, 5], [9, 6], [1, 9], [4, 8], [6, 10], [3, 11], [9, 9], [11, 9], [13, 8],
  [16, 9], [19, 8], [18, 10], [8, 11], [10, 12], [14, 11], [17, 12], [20, 11], [9, 14], [12, 14], [15, 15], [18, 14],
  [10, 16], [13, 17], [16, 17], [19, 16], [8, 18], [11, 19], [14, 20], [17, 19], [20, 20],
]

function MiniCode() {
  return (
    <svg className="k-pair__mini-code" viewBox="-1 -1 23 23">
      <rect x={-1} y={-1} width={23} height={23} fill="#FFFFFF" />
      {FINDERS.map(([x, y]) => (
        <g key={`${x}-${y}`} fill="#2F3338">
          <path d={`M${x} ${y}h7v7h-7z M${x + 1} ${y + 1}v5h5v-5z`} fillRule="evenodd" />
          <rect x={x + 2} y={y + 2} width={3} height={3} />
        </g>
      ))}
      {MODULES.map(([x, y]) => <rect key={`${x}-${y}`} x={x} y={y} width={1} height={1} fill="#2F3338" />)}
    </svg>
  )
}

function ScanPicture() {
  return (
    <div className="k-pair__scan" aria-hidden="true">
      {CORNERS.map((d, i) => <MarkerLine key={d} className="k-pair__corner" d={d} color="#2F3338" width={5} viewBox="0 0 290 290" w="100%" h="100%" delayMs={i * 120} />)}
      <div className="k-pair__mini-board"><MiniCode /></div>
      <div className="k-pair__scanbar tp-ruler-scan" />
    </div>
  )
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
  const [failure, setFailure] = useState<ErrorKind>('gone')
  const [code, setCode] = useState('')
  const [codeError, setCodeError] = useState<string | null>(null)
  const connectButtonRef = useRef<HTMLButtonElement>(null)
  const focusAfterChoice = useRef(false)

  useEffect(() => {
    if (!focusAfterChoice.current) return
    focusAfterChoice.current = false
    connectButtonRef.current?.focus()
  }, [name])

  function chooseName(value: string) {
    if (name === value) {
      connectButtonRef.current?.focus()
      return
    }
    focusAfterChoice.current = true
    setName(value)
  }

  function fail(kind: ErrorKind) {
    history.replaceState(null, '', '/')
    setPairingId(null)
    setFailure(kind)
    setStep('error')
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
        fail(errorKind(result))
      } else if (result.status === 'approved') {
        localStorage.setItem('tp.paired', '1')
        setStep('done')
      } else {
        setPairingId(result.pairingId)
        setStep(result.code ? 'code' : 'waiting')
      }
    } catch {
      fail('network')
    } finally {
      setBusy(false)
    }
  }

  async function sendCode(event: FormEvent<HTMLFormElement>) {
    event.preventDefault()
    if (busy || step !== 'code' || pairingId === null || code.length !== 4) return
    setBusy(true)
    setCodeError(null)
    const result = await confirmCode(pairingId, code)
    setBusy(false)
    if (result.kind === 'approved') {
      localStorage.setItem('tp.paired', '1')
      setStep('done')
    } else if (result.kind === 'wrong') {
      setCode('')
      setCodeError(p.codeWrong(result.left))
    } else if (result.kind === 'rate') {
      setCodeError(p.rateLimited)
    } else if (result.kind === 'network') {
      setCodeError(strings.connection.offlineHint)
    } else {
      fail(codeErrorKind(result))
    }
  }

  useEffect(() => {
    // A rejection on the board ("Reddet") or the pairing's end reaches the code screen too.
    if ((step !== 'waiting' && step !== 'code') || pairingId === null) return
    let active = true
    let polling = false
    const timer = window.setInterval(() => {
      if (polling) return
      polling = true
      void pairingStatus(pairingId).then((result) => {
        if (!active) return
        if (result.kind !== 'ok' || result.status === 'rejected' || result.status === 'expired') {
          fail(errorKind(result))
        } else if (result.status === 'approved') {
          localStorage.setItem('tp.paired', '1')
          setStep('done')
        }
      }).finally(() => { polling = false })
    }, 2000)
    return () => {
      active = false
      window.clearInterval(timer)
    }
  }, [step, pairingId])

  const err = errorView(failure)

  return (
    <Paper>
      <main className="k-pair">
        <header className="k-pair__top">
          <span className="tp-chip">{strings.app.name}</span>
          <SchoolMark theme={theme} size={42} />
        </header>

        <section key={step} className="k-pair__body">
          {step === 'scan' && (
            <>
              {forgotten && <div className="k-pair__banner" role="alert"><Icon name="uyari" size={22} />{p.forgotten}</div>}
              <Title text={p.scanTitle} />
              <p className="k-pair__text">{p.scanHint}</p>
              <ScanPicture />
              <ol className="k-pair__steps">
                {[p.step1, p.step2, p.step3].map((s, i) => <li key={s}><span className="k-pair__num" aria-hidden="true">{i + 1}</span>{s}</li>)}
              </ol>
            </>
          )}

          {step === 'name' && (
            <>
              <Title text={p.nameTitle} />
              <p className="k-pair__text">{p.nameHint}</p>
              <Label name={name} school={theme.schoolName} tilt={-1.2}><span className="tp-tape k-pair__tape" aria-hidden="true" /></Label>
              <form id="k-pair-form" className="k-pair__form" onSubmit={(event) => { void submit(event) }}>
                <label htmlFor="tp-device-name">{p.nameLabel}</label>
                <input id="tp-device-name" name="deviceName" type="text" value={name} onChange={(event) => setName(event.target.value)} maxLength={40} autoComplete="off" placeholder={strings.pairing.namePlaceholder} enterKeyHint="go" autoCapitalize="words" />
                <span className="k-pair__count" aria-live="polite">{`${name.length}/40`}</span>
                <div className="k-suggest">
                  <button className="k-suggest__chip tp-press" type="button" onClick={() => chooseName(p.suggestTeacher)}>{p.suggestTeacher}</button>
                  <button className="k-suggest__chip tp-press" type="button" onClick={() => chooseName(p.suggestLesson)}>{p.suggestLesson}</button>
                </div>
              </form>
            </>
          )}

          {step === 'waiting' && (
            <>
              <Title text={p.waitHeading} />
              <p className="k-pair__text">{p.waitBody}</p>
              <div className="k-pair__action">
                <span>{p.waitAction}</span>
                <MarkerLine className="k-pair__circle" d="M 150 6 C 292 4, 298 126, 150 126 C 2 126, 8 6, 152 8" color="#C8302A" width={4} viewBox="0 0 300 132" w="100%" h="100%" loop preserveAspectRatio="none" />
              </div>
              <Label name={name} school={theme.schoolName} tilt={1} />
              <p className="k-pair__text">{p.waitHint}</p>
            </>
          )}

          {step === 'code' && (
            <>
              <Title text={p.codeTitle} />
              <p className="k-pair__text">{p.codeBody}</p>
              <form id="k-code-form" className="k-pair__form" onSubmit={(event) => { void sendCode(event) }}>
                <label className="k-code">
                  <span className="k-code__label">{p.codeLabel}</span>
                  <input name="code" value={code} inputMode="numeric" autoComplete="one-time-code" enterKeyHint="go"
                    pattern="[0-9]*" aria-invalid={codeError !== null} autoFocus
                    onChange={(event) => setCode(event.target.value.replaceAll(/[^0-9]/g, '').slice(0, 4))} />
                  <span className="k-code__cells" aria-hidden="true">
                    {[0, 1, 2, 3].map((i) => (
                      <span key={i} className={i === code.length ? 'k-code__cell is-next' : 'k-code__cell'}>{code[i] ?? ''}</span>
                    ))}
                  </span>
                </label>
              </form>
              {codeError ? (
                <div className="k-pair__note k-pair__note--code" role="alert">
                  <MarkerLine className="k-pair__note-arrow" d="M52 44 C 30 40, 14 28, 8 6 M8 6 L 4 18 M8 6 L 18 12" color="#C8302A" width={3} viewBox="0 0 60 50" w={48} h={40} />
                  <span>{codeError}</span>
                </div>
              ) : <p className="k-pair__small">{p.codeHint}</p>}
              <Label name={name} school={theme.schoolName} tilt={1} />
            </>
          )}

          {step === 'done' && (
            <>
              <div className="k-pair__approved">
                <MarkerLine className="k-pair__tick" d="M10 70 C 30 84, 44 100, 56 118 C 80 70, 112 30, 152 8" color="#1C7C45" width={12} viewBox="0 0 160 130" w={120} h={98} />
                <Stamp text={p.stamp} date={stampDate(new Date())} />
              </div>
              <Title text={p.doneTitle} big />
              <p className="k-pair__text">{p.doneHint}</p>
              <p className="k-pair__small">{p.homeHint}</p>
              <Label name={name} school={theme.schoolName} tilt={-0.8}><StarSticker size={60} style={{ position: 'absolute', right: 6, top: -36 }} /></Label>
            </>
          )}

          {step === 'error' && (
            <>
              {/* D82w: an expired code is already said by the heading, body and margin note; only real errors get the red banner. */}
              {failure !== 'gone' && failure !== 'expired' && <div className="k-pair__banner" role="alert"><Icon name="uyari" size={22} />{err.banner}</div>}
              <Title text={err.heading} />
              <p className="k-pair__text">{err.body}</p>
              <div className="k-pair__crossed">
                <Label name={name} school={theme.schoolName} tilt={0} />
                <MarkerLine className="k-pair__cross" d="M160 12 C 290 6, 306 92, 270 150 C 230 196, 60 190, 20 140 C -8 96, 30 20, 168 16" color="#C8302A" width={4} viewBox="0 0 310 190" w="100%" h="100%" delayMs={200} preserveAspectRatio="none" />
              </div>
              {err.note && (
                <div className="k-pair__note">
                  <MarkerLine className="k-pair__note-arrow" d="M52 44 C 30 40, 14 28, 8 6 M8 6 L 4 18 M8 6 L 18 12" color="#C8302A" width={3} viewBox="0 0 60 50" w={48} h={40} delayMs={900} />
                  <span>{err.note}</span>
                </div>
              )}
            </>
          )}
        </section>

        <footer className="k-pair__bottom">
          {step === 'name' && (
            <button ref={connectButtonRef} form="k-pair-form" className="tp-btn tp-press" type="submit" disabled={busy || name.length === 0}>{p.connect}</button>
          )}
          {step === 'code' && (
            <button form="k-code-form" className="tp-btn tp-press" type="submit" disabled={busy || code.length !== 4}>{p.codeConfirm}</button>
          )}
          {step === 'done' && (
            <button className="tp-btn tp-press" type="button" onClick={() => {
              localStorage.setItem('tp.paired', '1')
              history.replaceState(null, '', '/')
              onStart()
            }}>{p.start}</button>
          )}
          {step === 'error' && (
            <button className="tp-btn tp-press" type="button" onClick={() => setStep('scan')}>{p.retry}</button>
          )}
          {(step === 'scan' || step === 'done') && <div className="k-pair__credit"><Credit width={140} /></div>}
        </footer>
      </main>
    </Paper>
  )
}
