import { getDocument, PDFWorker, version, type PDFDocumentLoadingTask } from 'pdfjs-dist/legacy/build/pdf.mjs'
import workerUrl from 'pdfjs-dist/legacy/build/pdf.worker.min.mjs?url'
import type { PdfBackend } from '../../../../tools/etap-spike/pdf/page.ts'

export function createPdfBackend(): PdfBackend {
  const port = new Worker(workerUrl, { type: 'module' })
  const worker = PDFWorker.create({ port })
  const tasks = new Set<PDFDocumentLoadingTask>()
  const base = new URL('./pdf-spike/', location.href.split('#')[0]).href
  return {
    version,
    async open(data) {
      const task = getDocument({
        data, worker, cMapUrl: `${base}cmaps/`, cMapPacked: true,
        standardFontDataUrl: `${base}standard_fonts/`, wasmUrl: `${base}wasm/`,
        iccUrl: `${base}iccs/`, useWasm: false, useSystemFonts: false, isOffscreenCanvasSupported: false,
      })
      tasks.add(task)
      try {
        const pdf = await task.promise
        return {
          total: pdf.numPages,
          async render(pageNumber, canvas, width, height) {
            const page = await pdf.getPage(pageNumber)
            const original = page.getViewport({ scale: 1 })
            const viewport = page.getViewport({ scale: Math.min(width / original.width, height / original.height) })
            const ratio = window.devicePixelRatio || 1
            canvas.width = Math.ceil(viewport.width * ratio)
            canvas.height = Math.ceil(viewport.height * ratio)
            canvas.style.width = `${viewport.width}px`
            canvas.style.height = `${viewport.height}px`
            await page.render({ canvas, viewport, transform: [ratio, 0, 0, ratio, 0, 0] }).promise
          },
          async destroy() { tasks.delete(task); await task.destroy() },
        }
      } catch (error) { tasks.delete(task); await task.destroy(); throw error }
    },
    destroy() { for (const task of tasks) void task.destroy(); tasks.clear(); worker.destroy(); port.terminate() },
  }
}
