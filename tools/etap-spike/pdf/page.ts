import { strings } from '../../../packages/theme/src/strings.ts'
import { PageProbe, summarize } from './probe.ts'
import './page.css'

export interface PdfDocument {
  total: number
  render(page: number, canvas: HTMLCanvasElement, width: number, height: number): Promise<void>
  destroy(): Promise<void>
}
export interface PdfBackend {
  version: string
  open(data: Uint8Array): Promise<PdfDocument>
  destroy(): void
}

const text = strings.pdfSpike

export function mountPdfSpike(host: HTMLElement, backend: PdfBackend, close: () => void) {
  const root = document.createElement('section')
  root.className = 'pdf-spike'
  const heading = document.createElement('h1')
  heading.textContent = text.title
  const hint = document.createElement('p')
  hint.textContent = text.hint
  const toolbar = document.createElement('div')
  toolbar.className = 'pdf-spike__toolbar'
  const input = document.createElement('input')
  input.type = 'file'
  input.accept = 'application/pdf,.pdf'
  input.id = 'pdf-spike-file'
  const fileLabel = document.createElement('label')
  fileLabel.htmlFor = input.id
  fileLabel.textContent = text.choose
  const button = (label: string) => {
    const node = document.createElement('button')
    node.type = 'button'
    node.textContent = label
    return node
  }
  const previous = button(text.previous)
  const next = button(text.next)
  const measure = button(text.measure)
  const download = button(text.download)
  const exit = button(text.close)
  toolbar.append(fileLabel, input, previous, next, measure, download, exit)
  const status = document.createElement('p')
  status.setAttribute('role', 'status')
  status.textContent = text.empty
  const viewport = document.createElement('div')
  viewport.className = 'pdf-spike__viewport'
  const canvas = document.createElement('canvas')
  canvas.setAttribute('aria-label', text.canvas)
  canvas.hidden = true
  viewport.append(canvas)
  const report = document.createElement('pre')
  report.className = 'pdf-spike__report'
  root.append(heading, hint, toolbar, status, viewport, report)
  host.replaceChildren(root)

  let disposed = false
  let busy = false
  let doc: PdfDocument | undefined
  let probe: PageProbe | undefined
  let sweepComplete = false
  let reportText = ''
  let measuredWidth = 0
  let measuredHeight = 0
  const update = () => {
    input.disabled = busy
    previous.disabled = busy || !probe || probe.page <= 1
    next.disabled = busy || !probe || probe.page >= probe.total
    measure.disabled = busy || doc?.total !== 20
    download.disabled = busy || !probe?.samples.length
    if (!probe) return
    const summary = summarize(probe.samples)
    reportText = [
      text.reportTitle,
      text.environment(backend.version, measuredWidth, measuredHeight, devicePixelRatio),
      text.page(probe.page, probe.total),
      text.summary(summary.count, summary.max, summary.p95),
      text.target,
      sweepComplete ? (summary.belowTarget ? text.underTarget : text.overTarget) : text.incomplete,
      text.fieldReminder,
      ...probe.samples.map((sample) => text.sample(sample.from, sample.to, sample.ms)),
    ].join('\n')
    report.textContent = reportText
  }
  const run = async (action: () => Promise<void>) => {
    if (busy || disposed) return
    busy = true
    status.textContent = text.working
    update()
    try {
      await action()
      if (!disposed && probe) status.textContent = text.page(probe.page, probe.total)
    } catch {
      if (!disposed) status.textContent = text.error
    } finally {
      busy = false
      if (!disposed) update()
    }
  }
  input.onchange = () => {
    const file = input.files?.[0]
    if (!file) return
    void run(async () => {
      await doc?.destroy()
      doc = undefined
      probe = undefined
      sweepComplete = false
      reportText = ''
      report.textContent = ''
      canvas.hidden = true
      const loaded = await backend.open(new Uint8Array(await file.arrayBuffer()))
      if (disposed) { await loaded.destroy(); return }
      doc = loaded
      probe = new PageProbe(doc.total, async (page) => {
        const bounds = viewport.getBoundingClientRect()
        measuredWidth = Math.floor(bounds.width)
        measuredHeight = Math.floor(bounds.height)
        await loaded.render(page, canvas, measuredWidth, measuredHeight)
        canvas.hidden = false
        // Include the browser's paint opportunity, not just the worker's render task.
        await new Promise<void>((resolve) => requestAnimationFrame(() => requestAnimationFrame(() => resolve())))
      })
      await probe.show(1)
    })
  }
  previous.onclick = () => void run(async () => { if (probe) await probe.show(probe.page - 1) })
  next.onclick = () => void run(async () => { if (probe) await probe.show(probe.page + 1) })
  measure.onclick = () => void run(async () => {
    if (!probe || probe.total !== 20) return
    sweepComplete = false
    probe.reset()
    for (let page = 1; page <= 20 && !disposed; page++) {
      await probe.show(page)
      if (!disposed) { status.textContent = text.page(page, probe.total); update() }
    }
    sweepComplete = !disposed
  })
  download.onclick = () => {
    const blob = new Blob([`${new Date().toISOString()}\n${navigator.userAgent}\n${reportText}\n`], { type: 'text/plain;charset=utf-8' })
    const url = URL.createObjectURL(blob)
    const link = document.createElement('a')
    link.href = url
    link.download = 'tahtapilot-pdf-olcum.txt'
    link.click()
    setTimeout(() => URL.revokeObjectURL(url), 1000)
  }
  exit.onclick = close
  update()
  return () => {
    disposed = true
    void doc?.destroy()
    backend.destroy()
    root.remove()
  }
}
