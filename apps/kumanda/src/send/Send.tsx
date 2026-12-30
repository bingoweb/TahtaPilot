import type { ComponentChildren } from 'preact'
import { useEffect, useRef, useState } from 'preact/hooks'
import type { BoardStateV2 } from '@tahtapilot/protocol'
import { Icon } from '@tahtapilot/assets/preact'
import type { IconName } from '@tahtapilot/assets'
import { strings } from '@tahtapilot/theme'
import { Sheet, type Send } from '../remote/ui.tsx'
import type { BoardLink, LinkStatus } from '../link/BoardLink.ts'
import { ackMessage } from '../feedback.ts'
import type { BagItem } from './bag.ts'
import { displayStem, reopenFromBag } from './bag.ts'
import { BATCH_MAX_FILES, BatchQueue, processBatch } from './batch.ts'
import { dataMegabytes, extensionFor, mediaFor, needsDataConfirmation, prepareFile, PrepareError, type PreparedFile } from './prepare.ts'
import { uploadFile, UploadError, WHOLE_BELOW } from './upload.ts'
import { browserRetry, withRetry } from './retry.ts'
import { keepAwake } from './wakeLock.ts'
import { LinkSheet } from './LinkSheet.tsx'
import { PasteSheet } from './PasteSheet.tsx'
import { readCopied, type Copied } from './clipboard.ts'
import { MEDIA_ICONS, SendingSheet, type SheetFile } from './SendingSheet.tsx'
import type { Shared } from './shareInbox.ts'
import { confirmOnScreen } from '../motion.ts'

const PICKER_ACCEPT = '.pdf,.docx,.doc,.odt,.rtf,.txt,.pptx,.ppt,.ppsx,.odp,.xlsx,.xls,.ods,.jpg,.jpeg,.png,.webp,.gif,.heic,.heif,.mp4,.webm,.mov,.mp3,.m4a,.wav,.ogg,application/pdf,image/*,video/mp4,video/webm,video/quicktime,audio/*'

function sendErrorMessage(error: unknown): string {
  if (error instanceof PrepareError) return strings.send[error.code]
  if (error instanceof UploadError && error.code !== 'declined') return strings.send[error.code]
  return strings.send.failedNetwork
}

/** Longer than for one file: the arrows to the others appear with it. */
const BATCH_OPENED_MS = 3000

/** A file as it is shown before it has been looked into. */
function unread(name: string): SheetFile {
  const ext = extensionFor(name)
  return { name, ext: ext ?? '', media: mediaFor(ext) }
}

export function SendPanel({ link, state, status, send, onSent, activeMaterialId, onActive,
  latestBatch, onLatestBatch, shared, onSharedHandled, notice = null, open = false, onOpenChange, children }: {
  link: BoardLink
  state: BoardStateV2 | null
  status: LinkStatus
  send: Send
  onSent: (item: Omit<BagItem, 'sentAt'>) => void
  activeMaterialId: string | null
  onActive: (id: string) => void
  latestBatch: readonly BagItem[]
  onLatestBatch: (items: BagItem[]) => void
  shared: Shared
  onSharedHandled: () => void
  /** Why the last command failed, shown where the hand is, whatever the page is scrolled to. */
  notice?: string | null
  /** The send sheet (the dock's "Gönder"); status, questions and the flight card show without it. */
  open?: boolean
  onOpenChange?: (open: boolean) => void
  /** Shown under the ways to send: the files sent before. */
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
  // The video being sent, and whether the board already plays it.
  const [sendingVideo, setSendingVideo] = useState<string | null>(null)
  const playedEarly = useRef(false)
  const openSceneId = state?.open?.materialId ?? null
  // What is on the screen now, and what was since the batch began: for work that began earlier.
  const onScreen = useRef(openSceneId)
  onScreen.current = openSceneId
  const seen = useRef(new Set<string>())
  if (openSceneId) seen.current.add(openSceneId)
  const playing = sendingVideo !== null && openSceneId === sendingVideo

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
    if (batchProcessing.current || batchSummary !== null) return
    const first = latestBatch.length >= 2 && activeMaterialId === latestBatch[0]?.materialId
    // Else the arrows came back to it, or another file is being sent.
    if (first && phase !== 'waiting' && phase !== 'opened') return
    if (!activeMaterialId || openSceneId !== activeMaterialId) {
      const another = latestBatch.some((item) => item.materialId === openSceneId)
      if (first && (phase === 'opened' || another)) endOpened()
      return
    }
    showOpened(first && phase === 'waiting' ? BATCH_OPENED_MS : undefined)
    return () => {
      if (openedTimer.current !== null) {
        clearTimeout(openedTimer.current)
        openedTimer.current = null
      }
    }
  }, [activeMaterialId, openSceneId, batchSummary, latestBatch])

  useEffect(() => {
    if (!playing) return
    playedEarly.current = true
    confirmOnScreen()
  }, [playing])

  useEffect(() => {
    // A video that started early was felt then; its last byte says nothing new.
    if (phase === 'opened' && !playedEarly.current) confirmOnScreen()
  }, [phase])

  function endOpened() {
    setPhase('idle')
    setSheetFile(null)
  }

  function showOpened(ms = 900) {
    setPhase('opened')
    releaseAwake()
    if (openedTimer.current !== null) clearTimeout(openedTimer.current)
    openedTimer.current = setTimeout(() => {
      openedTimer.current = null
      endOpened()
    }, ms)
  }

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

  function askData(size: number): Promise<boolean> {
    return new Promise((resolve) => {
      setPhase('idle')
      setBatchConfirmation({ mb: dataMegabytes(size), resolve: (ok) => {
        if (ok) setPhase('uploading')
        resolve(ok)
      } })
    })
  }

  async function transmit(prepared: PreparedFile, displayName: string) {
    working.current = true
    startAwake()
    setRetryFile(null)
    setSheetFile({ name: displayName, ext: prepared.ext, media: prepared.media })
    setPhase('uploading')
    setProgress(0)
    setError(null)
    const onWaiting = (waiting: boolean) => setPhase(waiting ? 'retrying' : 'uploading')
    try {
      const sent = await withRetry(
        () => {
          setPhase('uploading')
          setProgress(0)
          // Sent again, it is another file for the board.
          playedEarly.current = false
          setSendingVideo(null)
          return uploadFile(link, prepared, setProgress,
            prepared.durationMs === undefined || prepared.size <= WHOLE_BELOW ? undefined : setSendingVideo,
            onWaiting, askData)
        },
        browserRetry,
        onWaiting,
      )
      onSent({ ...(sent.sent ?? prepared), materialId: sent.materialId, displayName })
      onActive(sent.materialId)
      // It may have been closed on the board before its last byte was sent.
      if (playedEarly.current) showOpened()
      else setPhase('waiting')
    } catch (failure) {
      setPhase('idle')
      setSheetFile(null)
      if (!(failure instanceof UploadError && failure.code === 'declined')) setError(sendErrorMessage(failure))
      setRetryFile(failure instanceof UploadError && failure.code === 'failedNetwork'
        ? { prepared, displayName } : null)
      releaseAwake()
    } finally {
      setSendingVideo(null)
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
    setSheetFile(unread(file.name))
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
    playedEarly.current = false
    seen.current.clear()
    startAwake()
    setRetryFile(null)
    setError(null)
    setBatchSummary(null)
    onLatestBatch([])
    setBatchPosition(null)
    setProgress(0)
    const queue = new BatchQueue(files)
    let broughtBack: boolean | null = null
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
        onPreparing: (_index, item) => {
          setSheetFile(unread(item.displayName))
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
        upload: async (prepared, _index, _name, open) => {
          const onWaiting = (waiting: boolean) => setPhase(waiting ? 'retrying' : 'uploading')
          return withRetry(
            () => {
              setPhase('uploading')
              setProgress(0)
              return uploadFile(link, prepared, setProgress, undefined, onWaiting, askData, open)
            },
            browserRetry,
            onWaiting,
          )
        },
        onSent: (sent) => onSent({ ...sent.prepared, materialId: sent.materialId,
          displayName: sent.displayName }),
        openFirst: async ({ materialId }) => {
          broughtBack = await send('batch-first', 'file.open', { materialId })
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
      const first = result.sent[0]
      if (first) onActive(first.materialId)
      const whole = result.sent.length === queue.items.length
      if (!whole) setBatchSummary({ sent: result.sent.length, total: queue.items.length, failedNames: result.failedNames })
      // Closed on the board while the others were sent, it stays closed.
      const shows = broughtBack ?? (first !== undefined &&
        (onScreen.current === first.materialId || !seen.current.has(first.materialId)))
      if (first && whole && shows) {
        // The file on the screen, not the one that was sent last.
        setSheetFile({ name: first.displayName, ext: first.prepared.ext, media: first.prepared.media })
        setPhase('waiting')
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
          entry === next ? { ...entry, ...result.sent, materialId: result.materialId } : entry))
        onSent({ ...next, ...result.sent, materialId: result.materialId })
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
    : phase === 'uploading' && playing ? strings.send.playingEarly(progress)
    : phase === 'uploading' && sendingVideo !== null && !playedEarly.current && status === 'board-online'
      ? strings.send.uploadingVideo(progress)
    : incoming?.status === 'failed' ? strings.send.boardFailed
    : incoming?.status === 'downloading' ? strings.send.boardDownloading
    : phase === 'waiting' && !incoming && status !== 'board-online' ? strings.send.waitingBoard
    : phase === 'uploading' || phase === 'waiting' ? strings.send.uploading(progress) : null
  const batchIndex = openSceneId ? latestBatch.findIndex((item) => item.materialId === openSceneId) : -1

  const busy = working.current || pending !== null
  const closeSheet = () => onOpenChange?.(false)
  const tiles: { key: string; icon: IconName; label: string; note?: string; run: () => void }[] = [
    { key: 'file', icon: 'gonder', label: strings.send.file, note: strings.send.fileNote,
      run: () => filePicker.current?.click() },
    { key: 'photo', icon: 'kamera', label: strings.send.photo,
      run: () => cameraPicker.current?.click() },
    { key: 'link', icon: 'baglanti', label: strings.send.link,
      run: () => {
        clearPasteStatus()
        setCopiedUrl(null)
        setLinkOpen(true)
      } },
    { key: 'paste', icon: 'kopya', label: strings.send.paste,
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
        {notice && <p key="notice" className="k-error" role="alert"><Icon name="uyari" size={20} />{notice}</p>}
        {error && <p key="error" className="k-error" role="alert"><Icon name="uyari" size={20} />{error}</p>}
        {retryFile && error === strings.send.failedNetwork && (
          <button className="tp-btn tp-press"
            onClick={() => void transmit(retryFile.prepared, retryFile.displayName)}>{strings.send.retry}</button>
        )}
        {(statusText !== null || (sheetFile !== null && phase !== 'idle')) && (
        <div key="card" className="k-send__card">
        {sheetFile && phase !== 'idle' && (
          <SendingSheet file={sheetFile} phase={phase === 'retrying' ? 'uploading' : phase} progress={progress} />
        )}
        {statusText && (
          <div key="status" className={`k-send-status${phase === 'opened' && !batchLimit ? ' k-send-status--opened'
            : incoming?.status === 'failed' ? ' k-send-status--failed' : ''}`} role="status">
            <span>{phase === 'opened' && !batchLimit && <Icon name="onay" size={22} className="tp-check-draw" />}{statusText}</span>
          </div>
        )}
        </div>
        )}
        {batchSummary && batchSummary.failedNames.length > 0 && (
          <p key="failed" className="k-error" role="status">{strings.send.batchFailed(batchSummary.failedNames.join(', '))}</p>
        )}
      </div>

      {shared?.kind === 'files' && shared.files[0] && (
        <Sheet key="shared" question title={strings.share.confirmTitle} onClose={onSharedHandled}>
          <div className="k-sheet__body">
            <div className="k-send-file">
              <Icon name={MEDIA_ICONS[unread(shared.files[0].name).media]} size={26} />
              <strong>{shared.files[0].name}</strong>
            </div>
            {shared.files.length > 1 && <p className="k-hint">{strings.share.moreFiles(shared.files.length - 1)}</p>}
            <button className="tp-btn tp-press" autofocus onClick={() => {
              const files = shared.files
              onSharedHandled()
              void chooseMany(files)
            }}>{strings.send.confirm}</button>
            <button className="tp-btn tp-btn--quiet tp-press" onClick={onSharedHandled}>{strings.send.cancel}</button>
          </div>
        </Sheet>
      )}
      {pending && (
        <DataQuestion key="data" mb={dataMegabytes(pending.prepared.size)} name={pending.displayName} onAnswer={(ok) => {
          const next = pending
          setPending(null)
          if (ok) {
            void transmit(next.prepared, next.displayName)
          } else {
            setSheetFile(null)
            releaseAwake()
          }
        }} />
      )}
      {batchConfirmation && (
        <DataQuestion key="batch-data" mb={batchConfirmation.mb} onAnswer={(ok) => {
          const next = batchConfirmation
          setBatchConfirmation(null)
          next.resolve(ok)
        }} />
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
      {open && !linkOpen && !pasteOpen && (
        <Sheet key="sheet" title={strings.send.sheetTitle} onClose={closeSheet}>
          <div className="k-tiles">
            {tiles.map((tile, index) => (
              <button key={tile.key} data-tile className={index === 0 ? 'k-tile k-tile--main tp-press' : 'k-tile tp-press'} disabled={busy}
                autofocus={index === 0}
                onClick={(event) => {
                  if (tile.key === 'link') {
                    tile.run()
                    return
                  }
                  // The pickers lie outside the sheet, where nothing answers while it is open.
                  event.currentTarget.closest('dialog')?.close()
                  tile.run()
                  closeSheet()
                }}>
                <Icon name={tile.icon} size={index === 0 ? 28 : 24} />
                <span className="k-tile__text">
                  <strong>{tile.label}</strong>
                  {tile.note && <span className="k-tile__note">{tile.note}</span>}
                </span>
              </button>
            ))}
          </div>
          {children}
        </Sheet>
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

/** Asked before a large file spends the teacher's mobile data. */
export function DataQuestion({ mb, name, onAnswer }: { mb: number; name?: string; onAnswer: (ok: boolean) => void }) {
  return (
    <Sheet question title={strings.send.dataTitle} onClose={() => onAnswer(false)}>
      <div className="k-sheet__body">
        {name && <div className="k-send-file"><strong>{displayStem(name)}</strong></div>}
        <p className="k-sheet__question">{strings.send.dataConfirm(mb)}</p>
        <button className="tp-btn tp-press" autofocus onClick={() => onAnswer(true)}>{strings.send.confirm}</button>
        <button className="tp-btn tp-btn--quiet tp-press" onClick={() => onAnswer(false)}>{strings.send.cancel}</button>
      </div>
    </Sheet>
  )
}
