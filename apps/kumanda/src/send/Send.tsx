import { useEffect, useRef, useState } from 'react'
import type { BoardState, IntentType } from '@tahtapilot/protocol'
import { ZOOM_LEVELS } from '@tahtapilot/protocol'
import { Icon, Illustration } from '@tahtapilot/assets/react'
import type { IconName } from '@tahtapilot/assets'
import { strings } from '@tahtapilot/theme'
import { MarkerLine } from '@tahtapilot/scenes'
import type { BoardLink, LinkStatus } from '../link/BoardLink.ts'
import { ackMessage } from '../feedback.ts'
import type { BagItem } from './bag.ts'
import { displayStem, reopenFromBag } from './bag.ts'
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

const PICKER_ACCEPT = '.pdf,.docx,.doc,.odt,.rtf,.txt,.pptx,.ppt,.ppsx,.odp,.xlsx,.xls,.ods,.jpg,.jpeg,.png,.webp,.gif,.heic,.heif,.mp4,.webm,.mov,.mp3,.m4a,.wav,.ogg,application/pdf,image/*,video/mp4,video/webm,video/quicktime,audio/*'

type SendControl = (action: string, type: IntentType, args?: Record<string, unknown>) => Promise<void>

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
  latestBatch, onLatestBatch, shared, onSharedHandled, onSheetVisible }: {
  link: BoardLink
  state: BoardState | null
  status: LinkStatus
  send: SendControl
  onSent: (item: Omit<BagItem, 'sentAt'>) => void
  activeMaterialId: string | null
  onActive: (id: string) => void
  latestBatch: readonly BagItem[]
  onLatestBatch: (items: BagItem[]) => void
  shared: Shared
  onSharedHandled: () => void
  onSheetVisible?: (visible: boolean) => void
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
  const openSceneId = state?.scene.kind === 'content' ? state.scene.materialId : null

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
    onSheetVisible?.(sheetFile !== null && phase !== 'idle')
  }, [onSheetVisible, sheetFile, phase])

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
          await send('batch-first', 'content.open',
            { materialId: first.materialId, media: first.prepared.media })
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
    if (navigating || working.current || state?.scene.kind !== 'content') return
    const currentId = state.scene.materialId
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
    : incoming?.status === 'converting' ? strings.send.boardConverting
    : phase === 'waiting' && !incoming && status !== 'board-online' ? strings.send.waitingBoard
    : phase === 'uploading' || phase === 'waiting' ? strings.send.uploading(progress) : null
  const scene = state?.scene
  const content = scene?.kind === 'content' ? scene : null
  const batchIndex = content ? latestBatch.findIndex((item) => item.materialId === content.materialId) : -1
  const zoomIndex = content ? ZOOM_LEVELS.indexOf(content.zoom) : -1

  return (
    <div className="k-send">
      {content && latestBatch.length >= 2 && batchIndex >= 0 && (
        <div className="k-send-content-controls k-send-batch-nav">
          <button className="tp-btn tp-btn--quiet tp-press"
            disabled={batchIndex === 0 || navigating} aria-label={strings.content.prevFile}
            onClick={() => void moveBatch(-1)}><Icon name="onceki" size={24} /></button>
          <span>{strings.content.fileOf(batchIndex + 1, latestBatch.length)}</span>
          <button className="tp-btn tp-btn--quiet tp-press"
            disabled={batchIndex === latestBatch.length - 1 || navigating}
            aria-label={strings.content.nextFile}
            onClick={() => void moveBatch(1)}><Icon name="sonraki" size={24} /></button>
        </div>
      )}
      {content && (
        <div className="k-send-content-controls">
          {content.media === 'pdf' && (
            <>
              <button className="tp-btn tp-btn--quiet tp-press" disabled={content.page <= 1}
                aria-label={strings.content.prevPage}
                onClick={() => void send('page-prev', 'content.page', { delta: -1 })}>
                <Icon name="onceki" size={24} />
              </button>
              <span>{strings.content.pageOf(content.page, content.pageCount)}</span>
              <button className="tp-btn tp-btn--quiet tp-press"
                aria-label={strings.content.nextPage}
                disabled={content.pageCount === 0 || content.page >= content.pageCount}
                onClick={() => void send('page-next', 'content.page', { delta: 1 })}>
                <Icon name="sonraki" size={24} />
              </button>
            </>
          )}
          {(content.media === 'pdf' || content.media === 'image') && (
            <>
              <button className="tp-btn tp-btn--quiet tp-press" disabled={zoomIndex <= 0}
                aria-label={strings.content.zoomOut}
                onClick={() => void send('zoom-out', 'content.zoom', { level: ZOOM_LEVELS[zoomIndex - 1] })}>
                <Icon name="uzaklastir" size={24} />
              </button>
              <button className="tp-btn tp-btn--quiet tp-press" disabled={zoomIndex >= ZOOM_LEVELS.length - 1}
                aria-label={strings.content.zoomIn}
                onClick={() => void send('zoom-in', 'content.zoom', { level: ZOOM_LEVELS[zoomIndex + 1] })}>
                <Icon name="yakinlastir" size={24} />
              </button>
            </>
          )}
          {(content.media === 'video' || content.media === 'audio') && (
            <button className="tp-btn tp-btn--quiet tp-press" onClick={() => void send('play', content.playing ? 'content.pause' : 'content.play')}>
              <Icon name={content.playing ? 'duraklat' : 'devam'} size={24} />
              {content.playing ? strings.tools.timerPause : strings.tools.timerResume}
            </button>
          )}
          <button className="tp-btn tp-btn--quiet tp-press" onClick={() => void send('content-close', 'content.close')}>
            <Icon name="kapat" size={24} />{strings.edge.close}
          </button>
        </div>
      )}
      {error && <p className="k-error" role="alert"><Icon name="uyari" size={20} />{error}</p>}
      {retryFile && error === strings.send.failedNetwork && (
        <button className="tp-btn tp-btn--quiet"
          style={{ height: 'var(--tp-touch-phone)' }}
          onClick={() => void transmit(retryFile.prepared, retryFile.displayName)}>{strings.send.retry}</button>
      )}
      {statusText && (
        <div className={'k-send-status' + (phase === 'opened' && !batchLimit ? ' k-send-status--opened'
          : incoming?.status === 'failed' ? ' k-send-status--failed' : '')} role="status">
          <span>{phase === 'opened' && !batchLimit && <Icon name="onay" size={22} className="tp-check-draw" />}{statusText}</span>
          {(phase === 'uploading') && (
            <div className="k-send-progress" role="progressbar" aria-valuenow={progress} aria-valuemin={0} aria-valuemax={100}>
              <div style={{ width: progress + '%' }} />
            </div>
          )}
          {incoming?.status === 'failed' && incoming.reason === 'convert' && <span>{strings.send.convertHint}</span>}
        </div>
      )}
      {batchSummary && batchSummary.failedNames.length > 0 && (
        <p className="k-error" role="status">{strings.send.batchFailed(batchSummary.failedNames.join(', '))}</p>
      )}
      {shared?.kind === 'files' && shared.files[0] && (
        <div className="k-send-confirm" role="dialog" aria-modal="true">
          <div className={'k-send-sheet' + (shared.files.length > 1 ? ' k-send-sheet--stack' : '')}>
            <Icon name={sharedFileIcon(shared.files[0].name)} size={24} />
            <strong>{shared.files[0].name}</strong>
          </div>
          {shared.files.length > 1 && <p className="k-send-more">{strings.share.moreFiles(shared.files.length - 1)}</p>}
          <p>{strings.share.confirmTitle}</p>
          <button className="tp-btn tp-press" onClick={() => {
            const files = shared.files
            onSharedHandled()
            void chooseMany(files)
          }}>{strings.send.confirm}</button>
          <button className="tp-btn tp-btn--quiet tp-press"
            onClick={onSharedHandled}>{strings.send.cancel}</button>
        </div>
      )}
      {pending && (
        <div className="k-send-confirm" role="dialog" aria-modal="true">
          <div className="k-send-sheet">
            <span className={'k-badge k-badge--' + pending.prepared.media}>{pending.prepared.ext.toUpperCase()}</span>
            <strong>{pending.displayName}</strong>
          </div>
          <p>{strings.send.dataConfirm(dataMegabytes(pending.prepared.size))}</p>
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
      )}
      {batchConfirmation && (
        <div className="k-send-confirm" role="dialog" aria-modal="true">
          <p>{strings.send.dataConfirm(batchConfirmation.mb)}</p>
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
      {sheetFile && phase !== 'idle' && (
        <SendingSheet file={sheetFile} phase={phase === 'retrying' ? 'uploading' : phase} progress={progress} />
      )}
      {!linkOpen && !pasteOpen && <div className="k-send-actions">
        <button className="tp-btn tp-press" disabled={working.current || pending !== null}
          onClick={() => filePicker.current?.click()}><Icon name="gonder" size={24} />{strings.send.file}</button>
        <button className="tp-btn tp-btn--quiet tp-press" disabled={working.current || pending !== null}
          onClick={() => {
            clearPasteStatus()
            setCopiedUrl(null)
            setLinkOpen(true)
          }}><Icon name="baglanti" size={24} />{strings.send.link}</button>
        <button className="tp-btn tp-btn--quiet tp-press" disabled={working.current || pending !== null}
          onClick={() => cameraPicker.current?.click()}><Icon name="kamera" size={24} />{strings.send.photo}</button>
        <button className="tp-btn tp-btn--quiet tp-press" disabled={working.current || pending !== null}
          onClick={() => void pasteCopied()}><Icon name="gonder" size={24} />{strings.send.paste}</button>
      </div>}
      {pasteOpen && <PasteSheet onCopied={receiveCopied} onClose={() => setPasteOpen(false)} />}
      {linkOpen && <LinkSheet initialUrl={copiedUrl ?? (shared?.kind === 'link' ? shared.url : '')}
        onClose={() => {
          setLinkOpen(false)
          setCopiedUrl(null)
          if (shared?.kind === 'link') onSharedHandled()
        }}
        onSend={(url) => send('web-link', 'content.link', { url })} />}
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
    <div className="k-state-screen">
      <Illustration name="bos-canta" />
      <p>{strings.bag.empty}</p>
      {error && <p className="k-error" role="alert">{error}</p>}
    </div>
  )
  return (
    <div className="k-bag">
      <h2 className="k-bag-title">{strings.bag.title}</h2>
      {items.map((item, index) => (
        <div className="k-bag-row" key={item.materialId + '-' + index}>
          <MarkerLine className="k-bag-tick" d="M5 13 L10 18 L20 5" color="#C8302A" width={3.5} viewBox="0 0 24 24" w={22} h={22} />
          <span className="k-bag-file">
            <span className="k-bag-name">{displayStem(item.displayName)}</span>
            <span className="k-bag-meta">
              <span className={'k-badge k-badge--' + item.media}>
                <Icon name={BAG_ICONS[item.media]} size={14} />{item.ext.toUpperCase()}
              </span>
              <time className="k-bag-time">{new Date(item.sentAt).toLocaleTimeString('tr-TR', { hour: '2-digit', minute: '2-digit' })}</time>
            </span>
          </span>
          <button className="tp-btn tp-btn--quiet tp-press" disabled={busy !== null}
            onClick={() => void reopen(item)}>{strings.bag.reopen}</button>
        </div>
      ))}
      {busy && <div role="status">{strings.send.uploading(progress)}</div>}
      {error && <p className="k-error" role="alert"><Icon name="uyari" size={20} />{error}</p>}
    </div>
  )
}
