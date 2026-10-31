type StageEntry = { path: string; media: string }
type StageLookup = (materialId: string) => Promise<StageEntry | null>
type MediaFactory = (kind: 'video' | 'audio') => HTMLMediaElement
type PdfOpener = (path: string) => Promise<number>

export async function runStageSelfTest(
  lookup: StageLookup,
  makeMedia: MediaFactory,
  openPdf: PdfOpener,
): Promise<{ pdfPages: number; video: boolean; audio: boolean }> {
  const pdf = async (): Promise<number> => {
    try {
      const entry = await lookup('selftestpdf00000000000')
      if (!entry || entry.media !== 'pdf') return 0
      return await openPdf(entry.path)
    } catch {
      return 0
    }
  }

  const media = async (kind: 'video' | 'audio', id: string): Promise<boolean> => {
    let entry: StageEntry | null
    try {
      entry = await lookup(id)
    } catch {
      return false
    }
    if (!entry || entry.media !== kind) return false
    let element: HTMLMediaElement
    try {
      element = makeMedia(kind)
    } catch {
      return false
    }
    return new Promise<boolean>((resolve) => {
      let done = false
      const ready = () => finish(true)
      const error = () => finish(false)
      const timer = setTimeout(() => finish(false), 20_000)
      const finish = (ok: boolean) => {
        if (done) return
        done = true
        clearTimeout(timer)
        element.removeEventListener('canplay', ready)
        element.removeEventListener('error', error)
        element.removeAttribute('src')
        element.load()
        resolve(ok)
      }
      element.addEventListener('canplay', ready)
      element.addEventListener('error', error)
      try {
        element.muted = true
        element.preload = 'auto'
        element.src = entry.path
        element.load()
      } catch {
        finish(false)
      }
    })
  }

  const [pdfPages, video, audio] = await Promise.all([
    pdf(),
    media('video', 'selftestvideo000000000'),
    media('audio', 'selftestaudio000000000'),
  ])
  return { pdfPages, video, audio }
}
