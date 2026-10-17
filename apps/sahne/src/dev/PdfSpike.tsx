import { useEffect, useRef } from 'react'
import { mountPdfSpike } from '../../../../tools/etap-spike/pdf/page.ts'
import { createPdfBackend } from './pdfBackend.ts'

export default function PdfSpike({ onClose }: { onClose: () => void }) {
  const host = useRef<HTMLDivElement>(null)
  useEffect(() => {
    if (host.current) return mountPdfSpike(host.current, createPdfBackend(), onClose)
  }, [onClose])
  return <div ref={host} />
}
