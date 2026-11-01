import type { BoardLink } from '../link/BoardLink.ts'
import type { PreparedFile } from './prepare.ts'
import { uploadFile } from './upload.ts'

export type BagItem = PreparedFile & {
  materialId: string
  displayName: string
}

export function addToBag(items: readonly BagItem[], item: BagItem): BagItem[] {
  return [...items, item].slice(-10)
}

export async function reopenFromBag(
  link: BoardLink,
  item: BagItem,
  onProgress: (percent: number) => void,
): Promise<{ kind: 'opened' | 'reuploaded'; materialId: string }> {
  const ack = await link.send('content.open', { materialId: item.materialId, media: item.media })
  if (ack.ok) return { kind: 'opened', materialId: item.materialId }
  if (ack.code !== 'invalid_state') throw new Error(ack.code)
  const offer = await uploadFile(link, item, onProgress)
  return { kind: 'reuploaded', materialId: offer.materialId }
}
