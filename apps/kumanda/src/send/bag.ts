import type { BoardLink } from '../link/BoardLink.ts'
import type { PreparedFile } from './prepare.ts'
import { uploadFile, UploadError } from './upload.ts'

export type BagItem = Omit<PreparedFile, 'blob'> & {
  blob: Blob | null
  materialId: string
  displayName: string
  sentAt: number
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
): Promise<{ kind: 'opened' | 'reuploaded'; materialId: string }> {
  const ack = await link.send('content.open', { materialId: item.materialId, media: item.media })
  if (ack.ok) return { kind: 'opened', materialId: item.materialId }
  if (ack.code !== 'invalid_state') throw new Error(ack.code)
  if (item.blob === null) throw new UploadError('expired')
  const offer = await uploadFile(link, { ...item, blob: item.blob }, onProgress)
  return { kind: 'reuploaded', materialId: offer.materialId }
}
