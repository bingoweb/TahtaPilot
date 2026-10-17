import { useEffect, useRef, useState } from 'react'
import logoUrl from '@tahtapilot/assets/brand/png/app-icon-1024.png?url'
import { strings } from '@tahtapilot/theme'
import { PageProbe, summarize } from '../../../../tools/etap-spike/pdf/probe.ts'
import { createPdfBackend } from './pdfBackend.ts'
import { fixtureId, makePdfFixture } from './fixture.ts'
import './field.css'

export default function AutoPdf({ onComplete }: { onComplete: (data: unknown) => void }) {
  const canvasRef = useRef<HTMLCanvasElement>(null)
  const viewportRef = useRef<HTMLDivElement>(null)
  const [page, setPage] = useState(0)
  useEffect(() => {
    let stopped = false
    const backend = createPdfBackend()
    void (async () => {
      try {
        const img = new Image()
        img.src = logoUrl
        await img.decode()
        if (stopped) return
        const source = document.createElement('canvas')
        source.width = source.height = 1024
        const context = source.getContext('2d')
        if (!context) throw new Error('canvas unavailable')
        context.drawImage(img, 0, 0)
        const blob = await new Promise<Blob>((resolve, reject) => source.toBlob((value) => value ? resolve(value) : reject(new Error('jpeg unavailable')), 'image/jpeg', 0.9))
        const bytes = makePdfFixture(new Uint8Array(await blob.arrayBuffer()))
        const digest = await crypto.subtle.digest('SHA-256', bytes)
        const sha256 = [...new Uint8Array(digest)].map((n) => n.toString(16).padStart(2, '0')).join('')
        if (stopped) return
        const doc = await backend.open(bytes)
        if (stopped) return
        if (doc.total !== 20) throw new Error('fixture must have 20 pages')
        const area = viewportRef.current!.getBoundingClientRect()
        const probe = new PageProbe(doc.total, async (target) => {
          await doc.render(target, canvasRef.current!, area.width, area.height)
          await new Promise<void>((resolve) => requestAnimationFrame(() => requestAnimationFrame(() => resolve())))
        })
        for (let target = 1; target <= 20 && !stopped; target++) { await probe.show(target); if (!stopped) setPage(target) }
        if (!stopped) onComplete({ state: summarize(probe.samples).belowTarget && probe.samples.length === 19 ? 'passed' : 'failed', fixtureId, sha256, pages: doc.total, version: backend.version, width: area.width, height: area.height, devicePixelRatio, wasm: false, online: navigator.onLine, networkPolicy: 'CSP self-only; embedded PDF, worker, image, fonts and CMaps; no external URL', summary: summarize(probe.samples), samples: probe.samples })
      } catch {
        if (!stopped) onComplete({ state: 'failed', code: 'pdf_render_failed', fixtureId })
      }
    })()
    return () => { stopped = true; backend.destroy() }
  }, [onComplete])
  return <section className="field-pdf">
    <h1>{strings.fieldTests.tests.pdf}</h1>
    <p role="status">{page ? strings.fieldTests.pdfProgress(page) : strings.fieldTests.pdfReady}</p>
    <div className="field-pdf__canvas" ref={viewportRef}><canvas ref={canvasRef} aria-label={strings.pdfSpike.canvas} /></div>
    <p>{strings.fieldTests.autoPdfNote}</p>
  </section>
}
