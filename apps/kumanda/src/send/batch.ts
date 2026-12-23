import { dataMegabytes, needsDataConfirmation, type PreparedFile } from './prepare.ts'

export const BATCH_MAX_FILES = 10

export type BatchItem = {
  file: File
  displayName: string
  state: 'waiting' | 'sending' | 'sent' | 'failed'
  materialId?: string
  error?: string
}

export type SentBatchItem = {
  index: number
  displayName: string
  prepared: PreparedFile
  materialId: string
}

export class BatchQueue {
  readonly items: BatchItem[]

  constructor(files: readonly File[]) {
    this.items = files.slice(0, BATCH_MAX_FILES).map((file) => ({
      file, displayName: file.name, state: 'waiting',
    }))
  }

  next(): { index: number; item: BatchItem } | null {
    const index = this.items.findIndex((item) => item.state === 'waiting')
    if (index < 0) return null
    const item = this.items[index]!
    item.state = 'sending'
    return { index, item }
  }

  markSent(index: number, materialId: string): void {
    const item = this.items[index]!
    item.state = 'sent'
    item.materialId = materialId
    delete item.error
  }

  markFailed(index: number, message: string): void {
    const item = this.items[index]!
    item.state = 'failed'
    item.error = message
  }

  firstSentId(): string | null {
    return this.items.find((item) => item.state === 'sent')?.materialId ?? null
  }
}

export type BatchActions = {
  prepare(file: File, index: number): Promise<PreparedFile>
  confirmData(mb: number): Promise<boolean>
  upload(prepared: PreparedFile, index: number, displayName: string): Promise<{ materialId: string; sent?: PreparedFile }>
  errorMessage?: (error: unknown) => string
  onPreparing?: (index: number, item: BatchItem) => void
  onUploading?: (index: number, item: BatchItem, prepared: PreparedFile) => void
  onSent?: (sent: SentBatchItem) => void
  openFirst?: (first: SentBatchItem) => Promise<void>
}

export async function processBatch(
  queue: BatchQueue, actions: BatchActions,
): Promise<{ sent: SentBatchItem[]; failedNames: string[]; cancelled: boolean }> {
  const prepared = new Map<number, PreparedFile>()
  let totalSize = 0
  for (let index = 0; index < queue.items.length; index++) {
    const item = queue.items[index]!
    actions.onPreparing?.(index, item)
    try {
      const ready = await actions.prepare(item.file, index)
      prepared.set(index, ready)
      totalSize += ready.size
    } catch (error) {
      queue.markFailed(index, actions.errorMessage?.(error) ?? String(error))
    }
  }

  if (needsDataConfirmation(totalSize) && !(await actions.confirmData(dataMegabytes(totalSize)))) {
    return { sent: [], failedNames: [], cancelled: true }
  }

  const sent: SentBatchItem[] = []
  for (let next = queue.next(); next !== null; next = queue.next()) {
    const { item, index } = next
    const ready = prepared.get(index)!
    actions.onUploading?.(index, item, ready)
    try {
      const { materialId, sent: gone } = await actions.upload(ready, index, item.displayName)
      queue.markSent(index, materialId)
      const completed = { index, displayName: item.displayName, prepared: gone ?? ready, materialId }
      sent.push(completed)
      actions.onSent?.(completed)
    } catch (error) {
      queue.markFailed(index, actions.errorMessage?.(error) ?? String(error))
    }
  }

  if (sent.length >= 2) await actions.openFirst?.(sent[0]!)
  const failedNames = queue.items.filter((item) => item.state === 'failed')
    .map((item) => item.displayName)
  return { sent, failedNames, cancelled: false }
}
