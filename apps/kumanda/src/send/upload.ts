import type { BoardLink } from '../link/BoardLink.ts'
import type { PreparedFile } from './prepare.ts'

export type UploadResult = { kind: 'uploaded' | 'dedup'; materialId: string }
export type UploadFailure = 'failedType' | 'failedNetwork' | 'serverFull' | 'expired'

export class UploadError extends Error {
  constructor(readonly code: UploadFailure) { super(code) }
}

function failureForHTTP(status: number): UploadFailure {
  if (status === 410 || status === 415 || status === 422) return 'failedType'
  if (status === 507) return 'serverFull'
  return 'failedNetwork'
}

function putBlob(url: string, blob: Blob, onProgress: (percent: number) => void): Promise<void> {
  return new Promise((resolve, reject) => {
    const request = new XMLHttpRequest()
    request.open('PUT', url)
    request.upload.onprogress = (event) => {
      if (event.lengthComputable && event.total > 0) {
        onProgress(Math.min(100, Math.round(event.loaded * 100 / event.total)))
      }
    }
    request.onload = () => {
      if (request.status === 201) {
        onProgress(100)
        resolve()
      } else {
        reject(new UploadError(failureForHTTP(request.status)))
      }
    }
    request.onerror = () => reject(new UploadError('failedNetwork'))
    request.ontimeout = () => reject(new UploadError('failedNetwork'))
    request.onabort = () => reject(new UploadError('failedNetwork'))
    request.send(blob)
  })
}

export async function uploadFile(
  link: Pick<BoardLink, 'requestUpload'>,
  file: PreparedFile,
  onProgress: (percent: number) => void,
): Promise<UploadResult> {
  let offer: Awaited<ReturnType<BoardLink['requestUpload']>>
  try {
    offer = await link.requestUpload({ ext: file.ext, size: file.size, sha256: file.sha256 })
  } catch {
    throw new UploadError('failedNetwork')
  }
  if (offer.kind === 'error') {
    throw new UploadError(offer.code === 'spool_full' ? 'serverFull' :
      offer.code === 'bad_request' ? 'failedType' : 'failedNetwork')
  }
  if (offer.kind === 'dedup') {
    onProgress(100)
    return { kind: 'dedup', materialId: offer.materialId }
  }
  if (!/^\/v1\/transfer\/[A-Za-z0-9_-]+$/.test(offer.url)) throw new UploadError('failedNetwork')
  await putBlob(offer.url, file.blob, onProgress)
  return { kind: 'uploaded', materialId: offer.materialId }
}
