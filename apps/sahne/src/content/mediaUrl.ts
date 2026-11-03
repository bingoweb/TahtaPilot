// D100: WebKitGTK hands <video>/<audio> URLs straight to GStreamer, which has no source for the
// asset: scheme (MEDIA_ERR_SRC_NOT_SUPPORTED on ETAP 23). fetch() reads asset: fine, so media
// plays from a blob URL of the fetched file.
export type MediaUrl = { url: string; release: () => void }

export async function loadMediaUrl(path: string, signal?: AbortSignal): Promise<MediaUrl> {
  const response = await fetch(path, { signal })
  if (!response.ok) throw new Error('media fetch failed')
  const url = URL.createObjectURL(await response.blob())
  return { url, release: () => URL.revokeObjectURL(url) }
}
