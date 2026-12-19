import type { ComponentChildren } from 'preact'
import { useEffect, useRef, useState } from 'preact/hooks'
import type { BoardStateV2, PhoneIntentV2 } from '@tahtapilot/protocol'
import { Icon } from '@tahtapilot/assets/preact'
import type { IconName } from '@tahtapilot/assets'
import { strings } from '@tahtapilot/theme'
import { StateMark } from '../StateMark.tsx'
import type { BoardLink, LinkStatus } from '../link/BoardLink.ts'
import { ackMessage } from '../feedback.ts'
import type { BagItem } from './bag.ts'
import { bagWhen, displayStem, reopenFromBag } from './bag.ts'
import { BATCH_MAX_FILES, BatchQueue, processBatch } from './batch.ts'
import { dataMegabytes, extensionFor, needsDataConfirmation, prepareFile, PrepareError, type PreparedFile } from './prepare.ts'
import { uploadFile, UploadError } from './upload.ts'
import { browserRetryEnv, withRetry } from './retry.ts'
import { keepAwake } from './wakeLock.ts'
import { LinkSheet } from './LinkSheet.tsx'
import { PasteSheet } from './PasteSheet.tsx'
import { readCopied, type Copied } from './clipboard.ts'
import { SendingSheet, type SheetFile } from './SendingSheet.tsx'
import type { Shared } from './shareInbox.ts'
import { confirmOnScreen, openSheet, useBeforePaint } from '../motion.ts'

const PICKER_ACCEPT = '.pdf,.docx,.doc,.odt,.rtf,.txt,.pptx,.ppt,.ppsx,.odp,.xlsx,.xls,.ods,.jpg,.jpeg,.png,.webp,.gif,.heic,.heif,.mp4,.webm,.mov,.mp3,.m4a,.wav,.ogg,application/pdf,image/*,video/mp4,video/webm,video/quicktime,audio/*'

type SendControl = (action: string, type: PhoneIntentV2, args?: Record<string, unknown>) => Promise<void>

export function sendErrorMessage(error: unknown): string {
  if (error instanceof PrepareError) return strings.send[error.code]
  if (error instanceof UploadError) return strings.send[error.code]
  return strings.send.failedNetwork
}

function sharedFileIcon(name: string): IconName {
  const ext = extensionFor(name)
  if (ext && ['jpg', 'png', 'webp', 'gif', 'heic', 'heif'].includes(ext)) return 'gorsel'
  if (ext && ['mp4', 'webm', 'mov'].includes(ext)) return 'video'
  if (ext && ['mp3', 'm4a', 'wav', 'ogg'].includes(ext)) return 'ses'
  return 'pdf'
}

export function SendPanel({ link, state, status, send, onSent, activeMaterialId, onActive,
  latestBatch, onLatestBatch, shared, onSharedHandled, open = false, onOpenChange, children }: {
  link: BoardLink
  state: BoardStateV2 | null
  status: LinkStatus
  send: SendControl
  onSent: (item: Omit<BagItem, 'sentAt'>) => void
  activeMaterialId: string | null
  onActive: (id: string) => void
  latestBatch: readonly BagItem[]
  onLatestBatch: (items: BagItem[]) => void
  shared: Shared
  onSharedHandled: () => void
  /** The send sheet (the dock's "Gönder"); status, questions and the flight card show without it. */
  open?: boolean
  onOpenChange?: (open: boolean) => void
  /** Shown under the tiles: the recently sent files. */
  children?: ComponentChildren
}) {
  const filePicker = useRef<HTMLInputElement>(null)
  const cameraPicker = useRef<HTMLInputElement>(null)
  const [pending, setPending] = useState<{ prepared: PreparedFile; displayName: string } | null>(null)
  const [linkOpen, setLinkOpen] = useState(false)
  const [phase, setPhase] = useState<'idle' | 'preparing' | 'uploading' | 'retrying' | 'waiting' | 'opened'>('idle')
  const [progress, setProgress] = useState(0)
  const [error, setError] = useState<string | null>(null)
  const [sheetFile, setSheetFile] = useState<SheetFile | null>(null)
  const [retryFile, setRetryFile] = useState<{ prepared: PreparedFile; displayName: string } | null>(null)
  const [batchConfirmation, setBatchConfirmation] = useState<{ mb: number; resolve: (ok: boolean) => void } | null>(null)
  const [batchLimit, setBatchLimit] = useState(false)
  const [batchPosition, setBatchPosition] = useState<{ index: number; total: number } | null>(null)
  const [batchSummary, setBatchSummary] = useState<{ sent: number; total: number; failedNames: string[] } | null>(null)
  const [navigating, setNavigating] = useState(false)
  const openedTimer = useRef<ReturnType<typeof setTimeout> | null>(null)
  const limitTimer = useRef<ReturnType<typeof setTimeout> | null>(null)
  const pasteTimer = useRef<ReturnType<typeof setTimeout> | null>(null)
  const batchProcessing = useRef(false)
  const working = useRef(false)
  const awake = useRef<Promise<() => void> | null>(null)
  const [pasteOpen, setPasteOpen] = useState(false)
  const [copiedUrl, setCopiedUrl] = useState<string | null>(null)
  const [pasteEmpty, setPasteEmpty] = useState(false)
  const openSceneId = state?.open?.materialId ?? null
  const sheet = useRef<HTMLDivElement>(null)

  function startAwake() {
    if (awake.current === null) awake.current = keepAwake()
  }

  function releaseAwake() {
    const lock = awake.current
    awake.current = null
    if (lock) void lock.then((release) => release())
  }

  useEffect(() => () => {
    releaseAwake()
    if (openedTimer.current !== null) clearTimeout(openedTimer.current)
    if (limitTimer.current !== null) clearTimeout(limitTimer.current)
    if (pasteTimer.current !== null) clearTimeout(pasteTimer.current)
  }, [])

  useEffect(() => {
    if (shared?.kind === 'link') setLinkOpen(true)
  }, [shared])

  useEffect(() => {
    if (batchProcessing.current || batchSummary !== null ||
      (latestBatch.length >= 2 && activeMaterialId === latestBatch[0]?.materialId)) return
    if (!activeMaterialId || openSceneId !== activeMaterialId) return
    setPhase('opened')
    releaseAwake()
    if (openedTimer.current !== null) clearTimeout(openedTimer.current)
    openedTimer.current = setTimeout(() => {
      openedTimer.current = null
      setPhase('idle')
      setSheetFile(null)
    }, 900)
    return () => {
      if (openedTimer.current !== null) {
        clearTimeout(openedTimer.current)
        openedTimer.current = null
      }
    }
  }, [activeMaterialId, openSceneId, batchSummary, latestBatch])

  useEffect(() => {
    if (phase === 'opened') confirmOnScreen()
  }, [phase])

  useBeforePaint(() => {
    if (!open) return
    openSheet(sheet.current)
    sheet.current?.querySelector<HTMLElement>('[data-tile]')?.focus()
  }, [open])

  useEffect(() => {
    if (!open || linkOpen || pasteOpen) return
    const onKey = (event: KeyboardEvent) => { if (event.key === 'Escape') onOpenChange?.(false) }
    globalThis.addEventListener('keydown', onKey)
    return () => globalThis.removeEventListener('keydown', onKey)
  }, [open, linkOpen, pasteOpen, onOpenChange])

  function clearPasteStatus() {
    if (pasteTimer.current !== null) {
      clearTimeout(pasteTimer.current)
      pasteTimer.current = null
    }
    setPasteEmpty(false)
  }

  function receiveCopied(copied: Copied) {
    setPasteOpen(false)
    setError(null)
    clearPasteStatus()
    if (copied.kind === 'blocked') {
      setPasteOpen(true)
    } else if (copied.kind === 'empty') {
      setPasteEmpty(true)
      pasteTimer.current = setTimeout(() => {
        pasteTimer.current = null
        setPasteEmpty(false)
      }, 4000)
    } else if (copied.kind === 'files') {
      void chooseMany(copied.files)
    } else {
      setCopiedUrl(copied.url)
      setLinkOpen(true)
    }
  }

  async function pasteCopied() {
    receiveCopied(await readCopied())
  }

  async function transmit(prepared: PreparedFile, displayName: string) {
    working.current = true
    startAwake()
    setRetryFile(null)
    setSheetFile({ name: displayName, ext: prepared.ext, media: prepared.media })
    setPhase('uploading')
    setProgress(0)
    setError(null)
    try {
      const sent = await withRetry(
        () => {
          setPhase('uploading')
          setProgress(0)
          return uploadFile(link, prepared, setProgress)
        },
        browserRetryEnv(),
        (waiting) => setPhase(waiting ? 'retrying' : 'uploading'),
      )
      onSent({ ...prepared, materialId: sent.materialId, displayName })
      onActive(sent.materialId)
      setPhase('waiting')
    } catch (failure) {
      setPhase('idle')
      setSheetFile(null)
      setError(sendErrorMessage(failure))
      setRetryFile(failure instanceof UploadError && failure.code === 'failedNetwork'
        ? { prepared, displayName } : null)
      releaseAwake()
    } finally {
      working.current = false
    }
  }

  async function choose(file: File, photo: boolean) {
    if (working.current) return
    clearPasteStatus()
    working.current = true
    startAwake()
    setBatchSummary(null)
    setBatchPosition(null)
    onLatestBatch([])
    setRetryFile(null)
    const icon = sharedFileIcon(file.name)
    setSheetFile({
      name: file.name,
      ext: extensionFor(file.name) || '',
      media: icon === 'gorsel' ? 'image' : icon === 'video' ? 'video' : icon === 'ses' ? 'audio' : 'pdf',
    })
    setError(null)
    setPhase('preparing')
    setProgress(0)
    try {
      const prepared = await prepareFile(file)
      const displayName = photo
        ? strings.send.photoName(new Date().toLocaleTimeString('tr-TR', { hour: '2-digit', minute: '2-digit' }))
        : file.name
      setSheetFile({ name: displayName, ext: prepared.ext, media: prepared.media })
      if (needsDataConfirmation(prepared.size)) {
        setPending({ prepared, displayName })
        setPhase('idle')
      } else {
        working.current = false
        await transmit(prepared, displayName)
      }
    } catch (failure) {
      setPhase('idle')
      setSheetFile(null)
      setError(sendErrorMessage(failure))
      releaseAwake()
    } finally {
      working.current = false
    }
  }

  async function chooseMany(files: File[]) {
    if (working.current || files.length === 0) return
    if (files.length === 1) {
      await choose(files[0]!, false)
      return
    }
    clearPasteStatus()
    working.current = true
    batchProcessing.current = true
    startAwake()
    setRetryFile(null)
    setError(null)
    setBatchSummary(null)
    onLatestBatch([])
    setBatchPosition(null)
    setProgress(0)
    const queue = new BatchQueue(files)
    try {
      if (limitTimer.current !== null) {
        clearTimeout(limitTimer.current)
        limitTimer.current = null
      }
      setBatchLimit(false)
      if (files.length > BATCH_MAX_FILES) {
        setBatchLimit(true)
        limitTimer.current = setTimeout(() => {
          limitTimer.current = null
          setBatchLimit(false)
        }, 4000)
      }
      const result = await processBatch(queue, {
        prepare: (file) => prepareFile(file),
        errorMessage: sendErrorMessage,
        onPreparing: (_index, item) => {
          const icon = sharedFileIcon(item.displayName)
          setSheetFile({ name: item.displayName, ext: extensionFor(item.displayName) || '',
            media: icon === 'gorsel' ? 'image' : icon === 'video' ? 'video' : icon === 'ses' ? 'audio' : 'pdf' })
          setPhase('preparing')
        },
        confirmData: (mb) => new Promise<boolean>((resolve) => {
          setPhase('idle')
          setBatchConfirmation({ mb, resolve })
        }),
        onUploading: (index, item, ready) => {
          setBatchPosition({ index: index + 1, total: queue.items.length })
          setSheetFile({ name: item.displayName, ext: ready.ext, media: ready.media })
          setProgress(0)
          setPhase('uploading')
        },
        upload: async (prepared) => {
          const uploaded = await withRetry(
            () => {
              setPhase('uploading')
              setProgress(0)
              return uploadFile(link, prepared, setProgress)
            },
            browserRetryEnv(),
            (waiting) => setPhase(waiting ? 'retrying' : 'uploading'),
          )
          return uploaded.materialId
        },
        onSent: (sent) => onSent({ ...sent.prepared, materialId: sent.materialId,
          displayName: sent.displayName }),
        openFirst: async (first) => {
          await send('batch-first', 'file.open', { materialId: first.materialId })
        },
      })
      if (result.cancelled) {
        setPhase('idle')
        setSheetFile(null)
        return
      }
      const sentItems = result.sent.map((item): BagItem => ({
        ...item.prepared, materialId: item.materialId, displayName: item.displayName, sentAt: Date.now(),
      }))
      onLatestBatch(sentItems)
      if (result.sent[0]) onActive(result.sent[0].materialId)
      setBatchSummary({ sent: result.sent.length, total: queue.items.length, failedNames: result.failedNames })
      if (result.sent.length === queue.items.length) {
        setPhase('opened')
        if (openedTimer.current !== null) clearTimeout(openedTimer.current)
        openedTimer.current = setTimeout(() => {
          openedTimer.current = null
          setPhase('idle')
          setSheetFile(null)
          setBatchSummary(null)
        }, 3000)
      } else {
        setPhase('idle')
        setSheetFile(null)
      }
    } catch (failure) {
      setPhase('idle')
      setSheetFile(null)
      setError(sendErrorMessage(failure))
    } finally {
      batchProcessing.current = false
      working.current = false
      releaseAwake()
    }
  }

  async function moveBatch(delta: number) {
    const currentId = state?.open?.materialId
    if (navigating || working.current || !currentId) return
    const index = latestBatch.findIndex((item) => item.materialId === currentId)
    const next = latestBatch[index + delta]
    if (index < 0 || !next) return
    setNavigating(true)
    setError(null)
    try {
      const result = await reopenFromBag(link, next, setProgress)
      if (result.materialId !== next.materialId) {
        onLatestBatch(latestBatch.map((entry) =>
          entry === next ? { ...entry, materialId: result.materialId } : entry))
        onSent({ ...next, materialId: result.materialId })
      }
      onActive(result.materialId)
    } catch (failure) {
      setError(failure instanceof UploadError ? sendErrorMessage(failure) :
        failure instanceof Error ? ackMessage(failure.message) : strings.send.failedNetwork)
    } finally {
      setNavigating(false)
    }
  }

  const incoming = state?.incoming?.materialId === activeMaterialId ? state.incoming : null
  const statusText = pasteEmpty ? strings.send.pasteEmpty
    : batchLimit ? strings.send.batchLimit
    : batchSummary?.failedNames.length ? strings.send.batchDone(batchSummary.sent, batchSummary.total)
    : phase === 'opened' ? strings.send.opened
    : phase === 'preparing' ? strings.send.preparing
    : phase === 'retrying' ? strings.send.retrying
    : phase === 'uploading' && batchPosition
      ? strings.send.batchUploading(batchPosition.index, batchPosition.total, progress)
    : incoming?.status === 'failed' ? strings.send.boardFailed
    : incoming?.status === 'downloading' ? strings.send.boardDownloading
    : phase === 'waiting' && !incoming && status !== 'board-online' ? strings.send.waitingBoard
    : phase === 'uploading' || phase === 'waiting' ? strings.send.uploading(progress) : null
  const batchIndex = openSceneId ? latestBatch.findIndex((item) => item.materialId === openSceneId) : -1

  const busy = working.current || pending !== null
  const closeSheet = () => onOpenChange?.(false)
  const tiles: { key: string; icon: IconName; label: string; note: string; run: () => void }[] = [
    { key: 'file', icon: 'gonder', label: strings.send.file, note: strings.send.fileNote,
      run: () => filePicker.current?.click() },
    { key: 'photo', icon: 'kamera', label: strings.send.photo, note: strings.send.photoNote,
      run: () => cameraPicker.current?.click() },
    { key: 'link', icon: 'baglanti', label: strings.send.link, note: strings.send.linkNote,
      run: () => {
        clearPasteStatus()
        setCopiedUrl(null)
        setLinkOpen(true)
      } },
    { key: 'paste', icon: 'kopya', label: strings.send.paste, note: strings.send.pasteNote,
      run: () => void pasteCopied() },
  ]

  return (
    <div className="k-send">
      <div className="k-send__float">
        {latestBatch.length >= 2 && batchIndex >= 0 && (
          <div key="nav" className="k-send-batch-nav">
            <button className="k-round tp-press"
              disabled={batchIndex === 0 || navigating} aria-label={strings.content.prevFile}
              onClick={() => void moveBatch(-1)}><Icon name="onceki" size={24} /></button>
            <span>{strings.content.fileOf(batchIndex + 1, latestBatch.length)}</span>
            <button className="k-round tp-press"
              disabled={batchIndex === latestBatch.length - 1 || navigating}
              aria-label={strings.content.nextFile}
              onClick={() => void moveBatch(1)}><Icon name="sonraki" size={24} /></button>
          </div>
        )}
        {error && <p key="error" className="k-error" role="alert"><Icon name="uyari" size={20} />{error}</p>}
        {retryFile && error === strings.send.failedNetwork && (
          <button className="tp-btn tp-press"
            onClick={() => void transmit(retryFile.prepared, retryFile.displayName)}>{strings.send.retry}</button>
        )}
        {sheetFile && phase !== 'idle' && (
          <div key="card" className="k-send__card">
            <SendingSheet file={sheetFile} phase={phase === 'retrying' ? 'uploading' : phase} progress={progress} />
          </div>
        )}
        {statusText && (
          <div key="status" className={`k-send-status${phase === 'opened' && !batchLimit ? ' k-send-status--opened'
            : incoming?.status === 'failed' ? ' k-send-status--failed' : ''}`} role="status">
            <span>{phase === 'opened' && !batchLimit && <Icon name="onay" size={22} className="tp-check-draw" />}{statusText}</span>
            {(phase === 'uploading') && (
              <div className="k-send-progress" role="progressbar" aria-valuenow={progress} aria-valuemin={0} aria-valuemax={100}>
                <div style={{ width: `${progress}%` }} />
              </div>
            )}
          </div>
        )}
        {batchSummary && batchSummary.failedNames.length > 0 && (
          <p key="failed" className="k-error" role="status">{strings.send.batchFailed(batchSummary.failedNames.join(', '))}</p>
        )}
      </div>

      {shared?.kind === 'files' && shared.files[0] && (
        <div key="shared" className="k-sheet k-sheet--ask" role="dialog" aria-modal="true" aria-label={strings.share.confirmTitle}>
          <div className={`k-send-file${shared.files.length > 1 ? ' k-send-file--stack' : ''}`}>
            <Icon name={sharedFileIcon(shared.files[0].name)} size={26} />
            <strong>{shared.files[0].name}</strong>
          </div>
          {shared.files.length > 1 && <p className="k-send-more">{strings.share.moreFiles(shared.files.length - 1)}</p>}
          <p className="k-sheet__question">{strings.share.confirmTitle}</p>
          <div className="k-sheet-actions">
            <button className="tp-btn tp-press" onClick={() => {
              const files = shared.files
              onSharedHandled()
              void chooseMany(files)
            }}>{strings.send.confirm}</button>
            <button className="tp-btn tp-btn--quiet tp-press"
              onClick={onSharedHandled}>{strings.send.cancel}</button>
          </div>
        </div>
      )}
      {pending && (
        <div key="data" className="k-sheet k-sheet--ask" role="dialog" aria-modal="true" aria-label={strings.send.confirm}>
          <div className="k-send-file">
            <span className={'k-badge k-badge--' + pending.prepared.media}>{pending.prepared.ext.toUpperCase()}</span>
            <strong>{pending.displayName}</strong>
          </div>
          <p className="k-sheet__question">{strings.send.dataConfirm(dataMegabytes(pending.prepared.size))}</p>
          <div className="k-sheet-actions">
            <button className="tp-btn tp-press" onClick={() => {
              const next = pending
              setPending(null)
              void transmit(next.prepared, next.displayName)
            }}>{strings.send.confirm}</button>
            <button className="tp-btn tp-btn--quiet tp-press" onClick={() => {
              setPending(null)
              setSheetFile(null)
              releaseAwake()
            }}>{strings.send.cancel}</button>
          </div>
        </div>
      )}
      {batchConfirmation && (
        <div key="batch-data" className="k-sheet k-sheet--ask" role="dialog" aria-modal="true" aria-label={strings.send.confirm}>
          <p className="k-sheet__question">{strings.send.dataConfirm(batchConfirmation.mb)}</p>
          <div className="k-sheet-actions">
            <button className="tp-btn tp-press" onClick={() => {
              const next = batchConfirmation
              setBatchConfirmation(null)
              next.resolve(true)
            }}>{strings.send.confirm}</button>
            <button className="tp-btn tp-btn--quiet tp-press" onClick={() => {
              const next = batchConfirmation
              setBatchConfirmation(null)
              next.resolve(false)
            }}>{strings.send.cancel}</button>
          </div>
        </div>
      )}
      <input ref={filePicker} type="file" accept={PICKER_ACCEPT} multiple hidden onChange={(event) => {
        const chosen = Array.from(event.currentTarget.files ?? [])
        event.currentTarget.value = ''
        if (chosen.length) void chooseMany(chosen)
      }} />
      <input ref={cameraPicker} type="file" accept="image/*" capture="environment" hidden onChange={(event) => {
        const chosen = event.currentTarget.files?.[0]
        event.currentTarget.value = ''
        if (chosen) void choose(chosen, true)
      }} />
      {(open || linkOpen || pasteOpen) && <div key="backdrop" className="k-sheet-backdrop" aria-hidden="true" onClick={() => {
        if (linkOpen || pasteOpen) return
        closeSheet()
      }} />}
      {open && !linkOpen && !pasteOpen && (
        <div key="sheet" ref={sheet} className="k-sheet" role="dialog" aria-modal="true" aria-label={strings.send.sheetTitle}>
          <div className="k-sheet__head">
            <h2>{strings.send.sheetTitle}</h2>
            <button className="k-round tp-press" aria-label={strings.send.close} onClick={closeSheet}>
              <Icon name="kapat" size={22} />
            </button>
          </div>
          <div className="k-tiles">
            {tiles.map((tile) => (
              <button key={tile.key} data-tile className="k-tile tp-press" disabled={busy}
                onClick={() => {
                  tile.run()
                  if (tile.key !== 'link') closeSheet()
                }}>
                <span className="k-tile__icon"><Icon name={tile.icon} size={24} /></span>
                <span className="k-tile__text">
                  <strong>{tile.label}</strong>
                  <span className="k-tile__note">{tile.note}</span>
                </span>
                <Icon name="sonraki" size={20} className="k-tile__chev" />
              </button>
            ))}
          </div>
          {children}
        </div>
      )}
      {pasteOpen && <PasteSheet onCopied={(copied) => {
        receiveCopied(copied)
        closeSheet()
      }} onClose={() => setPasteOpen(false)} />}
      {linkOpen && <LinkSheet initialUrl={copiedUrl ?? (shared?.kind === 'link' ? shared.url : '')}
        onClose={() => {
          setLinkOpen(false)
          setCopiedUrl(null)
          closeSheet()
          if (shared?.kind === 'link') onSharedHandled()
        }}
        onSend={(url) => send('web-link', 'link.open', { url })} />}
    </div>
  )
}

const BAG_ICONS: Record<BagItem['media'], IconName> = {
  pdf: 'pdf', image: 'gorsel', video: 'video', audio: 'ses',
}

export function BagPanel({ items, link, onReopen, onExpired }: {
  items: readonly BagItem[]
  link: BoardLink
  onReopen: (item: BagItem, materialId: string) => void
  onExpired: (item: BagItem) => void
}) {
  const [busy, setBusy] = useState<string | null>(null)
  const [error, setError] = useState<string | null>(null)
  const [progress, setProgress] = useState(0)
  async function reopen(item: BagItem) {
    if (busy) return
    setBusy(item.materialId)
    setError(null)
    setProgress(0)
    try {
      const result = await reopenFromBag(link, item, setProgress)
      onReopen(item, result.materialId)
    } catch (failure) {
      setError(failure instanceof UploadError ? sendErrorMessage(failure) :
        failure instanceof Error ? ackMessage(failure.message) : strings.send.failedNetwork)
      if (failure instanceof UploadError && failure.code === 'expired') onExpired(item)
    } finally {
      setBusy(null)
    }
  }
  if (items.length === 0) return (
    <div className="k-state-screen" data-reveal>
      <StateMark kind="empty-log" />
      <strong>{strings.bag.title}</strong>
      <p>{strings.bag.empty}</p>
      {error && <p className="k-error" role="alert">{error}</p>}
    </div>
  )
  return (
    <div className="k-bag">
      <header className="k-section-head" data-reveal>
        <span className="k-kicker">{strings.bag.kicker}</span>
        <h2 className="k-title">{strings.bag.title}</h2>
      </header>
      <ol className="k-log">
        {items.map((item, index) => (
          <li className={`k-log__row k-log__row--${item.media}`} key={`${item.materialId}-${index}`} data-reveal>
            <span className="k-log__type" aria-hidden="true"><Icon name={BAG_ICONS[item.media]} size={22} /></span>
            <span className="k-log__file">
              <span className="k-log__name">{displayStem(item.displayName)}</span>
              <span className="k-log__meta">
                <span className={`k-badge k-badge--${item.media}`}>{item.ext.toUpperCase()}</span>
                <time dateTime={new Date(item.sentAt).toISOString()}>{bagWhen(item.sentAt)}</time>
              </span>
            </span>
            <button className="k-log__again tp-press" disabled={busy !== null}
              onClick={() => void reopen(item)}>{strings.bag.reopen}</button>
          </li>
        ))}
      </ol>
      {busy && <div className="k-send-status" role="status">{strings.send.uploading(progress)}</div>}
      {error && <p className="k-error" role="alert"><Icon name="uyari" size={20} />{error}</p>}
    </div>
  )
}
