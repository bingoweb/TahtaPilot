import type { BoardLink } from '../link/BoardLink.ts'
import type { PreparedFile } from './prepare.ts'
import { uploadFile, UploadError } from './upload.ts'
import { strings } from '@tahtapilot/theme'

export type BagItem = Omit<PreparedFile, 'blob'> & {
  blob: Blob | null
  materialId: string
  displayName: string
  sentAt: number
}

/** "Bugün 10:42", "Dün 10:42" or "12 Ara 10:42", by the phone's local calendar day. */
export function bagWhen(sentAt: number, now: number = Date.now()): string {
  const day = (at: number) => { const d = new Date(at); return new Date(d.getFullYear(), d.getMonth(), d.getDate()).getTime() }
  const time = new Date(sentAt).toLocaleTimeString('tr-TR', { hour: '2-digit', minute: '2-digit' })
  const days = Math.round((day(now) - day(sentAt)) / 86_400_000)
  const label = days === 0 ? strings.bag.today : days === 1 ? strings.bag.yesterday
    : new Date(sentAt).toLocaleDateString('tr-TR', { day: 'numeric', month: 'short' })
  return `${label} ${time}`
}

export function displayStem(name: string): string {
  const dot = name.lastIndexOf('.')
  if (dot <= 0 || dot === name.length - 1) return name
  return name.slice(0, dot) || name
}

export function addToBag(items: readonly BagItem[], item: BagItem): BagItem[] {
  return addBatchToBag(items, [item])
}

export function addBatchToBag(items: readonly BagItem[], sent: readonly BagItem[]): BagItem[] {
  return [...items, ...sent].slice(-10)
}

export function replaceBagMaterialId(items: readonly BagItem[], item: BagItem, materialId: string): BagItem[] {
  return items.map((entry) => entry === item ? { ...entry, materialId } : entry)
}

export async function reopenFromBag(
  link: BoardLink,
  item: BagItem,
  onProgress: (percent: number) => void,
): Promise<{ kind: 'opened' | 'reuploaded'; materialId: string; sent?: PreparedFile }> {
  const ack = await link.send('file.open', { materialId: item.materialId })
  if (ack.ok) return { kind: 'opened', materialId: item.materialId }
  if (ack.code !== 'invalid_state') throw new Error(ack.code)
  if (item.blob === null) throw new UploadError('expired')
  const offer = await uploadFile(link, { ...item, blob: item.blob }, onProgress)
  return { kind: 'reuploaded', materialId: offer.materialId, ...(offer.sent ? { sent: offer.sent } : {}) }
}
