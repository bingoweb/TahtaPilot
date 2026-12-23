import type { TargetedSubmitEvent } from 'preact'
import { useEffect, useRef, useState } from 'preact/hooks'
import { Icon } from '@tahtapilot/assets/preact'
import { Credit, SchoolMark } from '@tahtapilot/scenes'
import { focusOnMount, useBeforePaint, useReveal } from '../motion.ts'
import { defaultTheme, strings, type ThemePack } from '@tahtapilot/theme'
import { deviceKey } from '../link/deviceKey.ts'
import { entryRoute } from './entry.ts'
import { confirmCode, pairingStatus, redeem } from './pairingApi.ts'
import { forgetPairing, hasBoard, keepPairing, keptPairing, lastName, rememberName } from './pairingMemory.ts'
import { codeErrorKind, errorKind, errorView, stampDate, type ErrorKind } from './pairingView.ts'

type Step = 'scan' | 'name' | 'waiting' | 'code' | 'done' | 'error'
const p = strings.pairing
/** A board that has not shown the digits by now is unlikely to. */
const SHOWN_WITHIN = 15_000
/** This many unanswered status checks in a row mean the phone is offline. */
const OFFLINE_AFTER = 3

/**
 * A reload while the digits wait (the phone slept, the page was closed by
 * mistake) goes back to them; a new QR code starts over.
 */
function resumable() {
  return entryRoute(false, location.pathname) === 'redeem' ? null : keptPairing()
}

function Title({ text }: { text: string }) {
  return <h1 className="k-pair__title" data-reveal>{text}</h1>
}

/** The three numbered steps of pairing; `current` is 0-based, 3 means all done. */
function Steps({ current }: { current: number }) {
  return (
    <ol className="k-steps" data-reveal>
      {p.stepNames.map((label, i) => (
        <li key={label} className={i < current ? 'is-done' : i === current ? 'is-current' : undefined}
          aria-current={i === current ? 'step' : undefined}>
          <span className="k-steps__num">{i < current ? <Icon name="onay" size={14} /> : i + 1}</span>
          {label}
        </li>
      ))}
    </ol>
  )
}

/**
 * What the board's notification will show for this phone: its name and school,
 * as a plain record. `state` marks it approved (with the date) or ended.
 */
function Summary({ name, school, state = 'open', date, note }: {
  name: string
  school: string | null
  state?: 'open' | 'approved' | 'void'
  date?: string
  note?: string | null
}) {
  return (
    <section className={`k-summary k-summary--${state}`} data-reveal>
      <h2 className="k-summary__head">{p.summaryTitle}</h2>
      <dl className="k-summary__rows">
        <div><dt>{p.labelName}</dt><dd>{name.trim() || p.labelEmpty}</dd></div>
        {school && <div><dt>{p.labelSchool}</dt><dd>{school}</dd></div>}
      </dl>
      {state === 'approved' && date && (
        <p className="k-summary__status k-summary__status--ok"><Icon name="onay" size={18} />{p.approvedOn(date)}</p>
      )}
      {state === 'void' && note && (
        <p className="k-summary__status k-summary__status--void"><Icon name="uyari" size={18} />{note}</p>
      )}
    </section>
  )
}

export function Pairing({ theme, forgotten = false, onStart }: {
  theme: ThemePack
  forgotten?: boolean
  onStart: () => void
}) {
  const [step, setStep] = useState<Step>(() => {
    if (entryRoute(false, location.pathname) === 'redeem') return 'name'
    const kept = resumable()
    return kept ? (kept.code ? 'code' : 'waiting') : 'scan'
  })
  const [name, setName] = useState(() => resumable()?.name ?? lastName())
  const [busy, setBusy] = useState(false)
  const [pairingId, setPairingId] = useState<string | null>(() => resumable()?.pairingId ?? null)
  const [shown, setShown] = useState(false)
  const [late, setLate] = useState(false)
  const [offline, setOffline] = useState(false)
  const [failure, setFailure] = useState<ErrorKind>('gone')
  const [code, setCode] = useState('')
  const [codeError, setCodeError] = useState<string | null>(null)
  const [nameError, setNameError] = useState<string | null>(null)
  const connectButtonRef = useRef<HTMLButtonElement>(null)
  const focusAfterChoice = useRef(false)
  const body = useRef<HTMLElement>(null)

  useBeforePaint(() => {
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

  function paired() {
    forgetPairing()
    localStorage.setItem('tp.paired', '1')
    setStep('done')
  }

  function fail(kind: ErrorKind) {
    forgetPairing()
    history.replaceState(null, '', '/')
    setPairingId(null)
    setFailure(kind)
    setStep('error')
  }

  async function submit(event: TargetedSubmitEvent<HTMLFormElement>) {
    event.preventDefault()
    if (busy || step !== 'name' || name.trim().length === 0) return
    setBusy(true)
    setNameError(null)
    try {
      const keys = await deviceKey()
      const invite = location.pathname.slice('/e/'.length)
      const result = await redeem(invite, name.trim(), keys)
      // The invite is still good: stay here with it and try again.
      if (result.kind === 'network' || result.kind === 'rate') {
        setNameError(result.kind === 'rate' ? p.rateLimited : strings.connection.offlineHint)
        return
      }
      history.replaceState(null, '', '/')
      if (result.kind !== 'ok' || result.status === 'rejected' || result.status === 'expired') {
        fail(errorKind(result))
      } else if (result.status === 'approved') {
        rememberName(name.trim())
        paired()
      } else {
        rememberName(name.trim())
        keepPairing({ pairingId: result.pairingId, name: name.trim(), code: result.code === true })
        setPairingId(result.pairingId)
        setShown(false)
        setStep(result.code ? 'code' : 'waiting')
      }
    } catch {
      fail('network')
    } finally {
      setBusy(false)
    }
  }

  async function sendCode(event: TargetedSubmitEvent<HTMLFormElement>) {
    event.preventDefault()
    if (busy || step !== 'code' || pairingId === null || code.length !== 4) return
    setBusy(true)
    setCodeError(null)
    const result = await confirmCode(pairingId, code)
    setBusy(false)
    if (result.kind === 'approved') {
      paired()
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
    let misses = 0
    setLate(false)
    setOffline(false)
    const look = () => {
      if (polling) return
      polling = true
      void pairingStatus(pairingId).then((result) => {
        if (!active) return
        // A dropped or slow line does not end the pairing: the next look may get through.
        if (result.kind === 'network' || result.kind === 'rate') {
          misses += 1
          if (misses >= OFFLINE_AFTER) setOffline(true)
          return
        }
        misses = 0
        setOffline(false)
        if (result.kind !== 'ok' || result.status === 'rejected' || result.status === 'expired') {
          fail(errorKind(result))
        } else if (result.status === 'approved') {
          paired()
        } else if (result.shown) {
          setShown(true)
        }
      }).finally(() => { polling = false })
    }
    const timer = globalThis.setInterval(look, 2000)
    const slow = globalThis.setTimeout(() => setLate(true), SHOWN_WITHIN)
    // A phone that slept while the teacher walked to the board looks at once.
    document.addEventListener('visibilitychange', look)
    return () => {
      active = false
      globalThis.clearInterval(timer)
      globalThis.clearTimeout(slow)
      document.removeEventListener('visibilitychange', look)
    }
  }, [step, pairingId])

  const err = errorView(failure)
  useReveal(body, [step])

  const stepIndex = step === 'scan' ? 0 : step === 'name' ? 1 : step === 'done' ? 3 : 2

  return (
    <div className="k-app">
      <header className="k-top">
        <div className="k-top__row">
          <SchoolMark theme={theme} size={40} />
          <div className="k-top__text">
            <small>{strings.app.pairingLabel}</small>
            <strong>{theme.id !== defaultTheme.id ? theme.schoolName : p.headerTitle}</strong>
          </div>
        </div>
      </header>
      <main className="k-pair">
        <section key={step} className="k-pair__body" ref={body}>
          {step !== 'error' && <Steps current={stepIndex} />}

          {step === 'scan' && (
            <>
              {forgotten && <div className="k-pair__banner" role="alert"><Icon name="uyari" size={22} />{p.forgotten}</div>}
              <Title text={p.scanTitle} />
              <p className="k-pair__text" data-reveal>{p.scanHint}</p>
              <ol className="k-pair__steps" data-reveal>
                {[p.step1, p.step2, p.step3].map((s, i) => <li key={s}><span className="k-pair__num" aria-hidden="true">{i + 1}</span>{s}</li>)}
              </ol>
            </>
          )}

          {step === 'name' && (
            <>
              <Title text={p.nameTitle} />
              <p className="k-pair__text" data-reveal>{p.nameHint}</p>
              <form id="k-pair-form" className="k-pair__form" onSubmit={(event) => { void submit(event) }} data-reveal>
                <label htmlFor="tp-device-name">{p.nameLabel}</label>
                <input id="tp-device-name" name="deviceName" type="text" value={name} onInput={(event) => setName(event.currentTarget.value)} maxLength={40} autoComplete="off" placeholder={strings.pairing.namePlaceholder} enterKeyHint="go" autoCapitalize="words" />
                <span className="k-pair__count" aria-live="polite">{`${name.length}/40`}</span>
                <div className="k-suggest">
                  <button className="k-suggest__chip tp-press" type="button" onClick={() => chooseName(p.suggestTeacher)}>{p.suggestTeacher}</button>
                  <button className="k-suggest__chip tp-press" type="button" onClick={() => chooseName(p.suggestLesson)}>{p.suggestLesson}</button>
                </div>
              </form>
              {nameError && <p className="k-pair__note" role="alert"><Icon name="uyari" size={20} />{nameError}</p>}
              <Summary name={name} school={theme.id !== defaultTheme.id ? theme.schoolName : null} />
            </>
          )}

          {step === 'waiting' && (
            <>
              <Title text={p.waitHeading} />
              <p className="k-pair__text" data-reveal>{p.waitBody}</p>
              <div className="k-pair__action" data-reveal>
                <Icon name="yukleniyor" size={20} className="tp-spin" />
                <span>{p.waitAction}</span>
              </div>
              <Summary name={name} school={theme.id !== defaultTheme.id ? theme.schoolName : null} />
              <p className="k-pair__small" data-reveal>{p.waitHint}</p>
            </>
          )}

          {step === 'code' && (
            <>
              <Title text={p.codeTitle} />
              <p className="k-pair__text" data-reveal>{p.codeBody}</p>
              {/* Where the digits are: said as it happens, so nobody stares at an empty board. */}
              <p className={offline || (late && !shown) ? 'k-pair__note' : 'k-pair__action'} role="status">
                {offline
                  ? <><Icon name="uyari" size={20} />{strings.connection.offlineHint}</>
                  : shown
                    ? <><Icon name="onay" size={20} />{p.codeShown}</>
                    : late
                      ? <><Icon name="uyari" size={20} />{p.codeLate}</>
                      : <><Icon name="yukleniyor" size={20} className="tp-spin" />{p.codeSending}</>}
              </p>
              <form id="k-code-form" className="k-pair__form" onSubmit={(event) => { void sendCode(event) }} data-reveal>
                <label className="k-code">
                  <span className="k-code__label">{p.codeLabel}</span>
                  <input name="code" value={code} inputMode="numeric" autoComplete="one-time-code" enterKeyHint="go"
                    pattern="[0-9]*" aria-invalid={codeError !== null} ref={focusOnMount}
                    onInput={(event) => {
                      const digits = event.currentTarget.value.replaceAll(/[^0-9]/g, '').slice(0, 4)
                      // An unchanged state renders nothing, so the field drops the refused character itself.
                      event.currentTarget.value = digits
                      setCode(digits)
                    }} />
                  <span className="k-code__cells" aria-hidden="true">
                    {[0, 1, 2, 3].map((i) => (
                      <span key={i} className={(i === code.length ? 'k-code__cell is-next' : 'k-code__cell') + (i < code.length ? ' is-filled' : '')}>{code[i] ?? ''}</span>
                    ))}
                  </span>
                </label>
              </form>
              {codeError
                ? <p className="k-pair__note" role="alert"><Icon name="uyari" size={20} />{codeError}</p>
                : <p className="k-pair__info" data-reveal><Icon name="uyari" size={20} />{p.codeHint}</p>}
              <Summary name={name} school={theme.id !== defaultTheme.id ? theme.schoolName : null} />
            </>
          )}

          {step === 'done' && (
            <>
              <div className="k-pair__done" data-reveal><Icon name="onay" size={32} /></div>
              <Title text={p.doneTitle} />
              <p className="k-pair__text" data-reveal>{p.doneHint}</p>
              <Summary name={name} school={theme.id !== defaultTheme.id ? theme.schoolName : null} state="approved" date={stampDate(new Date())} />
              <p className="k-pair__small" data-reveal>{p.homeHint}</p>
            </>
          )}

          {step === 'error' && (
            <>
              {/* An expired code is already said by the heading, body and note; only real errors get the banner. */}
              {failure !== 'gone' && failure !== 'expired' && <div className="k-pair__banner" role="alert"><Icon name="uyari" size={22} />{err.banner}</div>}
              <Title text={err.heading} />
              <p className="k-pair__text" data-reveal>{err.body}</p>
              <Summary name={name} school={theme.id !== defaultTheme.id ? theme.schoolName : null} state="void" note={err.note} />
            </>
          )}
        </section>

        <footer className="k-pair__bottom">
          {step === 'name' && (
            <button key="name" ref={connectButtonRef} form="k-pair-form" className="tp-btn tp-press" type="submit" disabled={busy || name.trim().length === 0}>{p.connect}</button>
          )}
          {step === 'code' && (
            <button key="code" form="k-code-form" className="tp-btn tp-press" type="submit" disabled={busy || code.length !== 4}>{p.codeConfirm}</button>
          )}
          {step === 'done' && (
            <button key="done" className="tp-btn tp-press" type="button" onClick={() => {
              localStorage.setItem('tp.paired', '1')
              history.replaceState(null, '', '/')
              onStart()
            }}>{p.start}</button>
          )}
          {/* A phone that already has a board goes back to it: its code did not work. */}
          {step === 'error' && (hasBoard()
            ? <button key="back" className="tp-btn tp-press" type="button" onClick={onStart}>{p.start}</button>
            : <button key="error" className="tp-btn tp-press" type="button" onClick={() => { setCode(''); setCodeError(null); setStep('scan') }}>{p.retry}</button>
          )}
          {(step === 'scan' || step === 'done') && <div className="k-credit"><Credit width={150} /></div>}
        </footer>
      </main>
    </div>
  )
}
