import { strings } from '@tahtapilot/theme'
import { firstHttpUrl } from './linkInput.ts'

export type Copied =
  | { kind: 'files'; files: File[] }
  | { kind: 'link'; url: string }
  | { kind: 'empty' }
  | { kind: 'blocked' }

const IMAGE_TYPES = ['image/png', 'image/jpeg', 'image/webp', 'image/gif'] as const
const IMAGE_EXTENSIONS: Record<(typeof IMAGE_TYPES)[number], string> = {
  'image/png': 'png',
  'image/jpeg': 'jpg',
  'image/webp': 'webp',
  'image/gif': 'gif',
}

function imageFile(blob: Blob, type: (typeof IMAGE_TYPES)[number]): File {
  const time = new Date().toLocaleTimeString('tr-TR', { hour: '2-digit', minute: '2-digit' })
  return new File([blob], `${strings.send.photoName(time)}.${IMAGE_EXTENSIONS[type]}`, { type })
}

export function copiedFromPaste(clipboardData: DataTransfer): Copied {
  const images = Array.from(clipboardData.files)
    .filter((file) => IMAGE_TYPES.some((type) => type === file.type))
    .slice(0, 10)
    .map((file) => imageFile(file, file.type as (typeof IMAGE_TYPES)[number]))
  if (images.length) return { kind: 'files', files: images }
  const url = firstHttpUrl(clipboardData.getData('text/plain'))
  return url ? { kind: 'link', url } : { kind: 'empty' }
}

export async function readCopied(): Promise<Copied> {
  try {
    if (navigator.clipboard?.read) {
      const items = await navigator.clipboard.read()
      const files: File[] = []
      for (const item of items) {
        const imageType = IMAGE_TYPES.find((type) => item.types.includes(type))
        if (!imageType) continue
        files.push(imageFile(await item.getType(imageType), imageType))
        if (files.length === 10) break
      }
      if (files.length) return { kind: 'files', files }
      for (const item of items) {
        if (!item.types.includes('text/plain')) continue
        const url = firstHttpUrl(await (await item.getType('text/plain')).text())
        if (url) return { kind: 'link', url }
      }
      return { kind: 'empty' }
    }
    if (navigator.clipboard?.readText) {
      const url = firstHttpUrl(await navigator.clipboard.readText())
      return url ? { kind: 'link', url } : { kind: 'empty' }
    }
    return { kind: 'blocked' }
  } catch {
    return { kind: 'blocked' }
  }
}
