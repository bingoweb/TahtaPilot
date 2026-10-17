import { strings } from '@tahtapilot/theme'

export const fixtureId = 'TahtaPilot-20p-image-text-v1'

// PDF test data, not product artwork. Optional JPEG comes from the existing app icon.
export function makePdfFixture(jpeg?: Uint8Array): Uint8Array<ArrayBuffer> {
  const encoder = new TextEncoder()
  const text = (value: string) => encoder.encode(value)
  const objects: Uint8Array[] = [text('<< /Type /Catalog /Pages 2 0 R >>'), new Uint8Array(), text('<< /Type /Font /Subtype /Type1 /BaseFont /Helvetica >>')]
  const join = (pieces: Uint8Array[]) => {
    const out = new Uint8Array(pieces.reduce((size, piece) => size + piece.length, 0))
    let offset = 0
    for (const piece of pieces) { out.set(piece, offset); offset += piece.length }
    return out
  }
  const stream = (dict: string, bytes: Uint8Array) => join([text(`<< ${dict} /Length ${bytes.length} >>\nstream\n`), bytes, text('\nendstream')])
  const kids: string[] = []
  for (let page = 1; page <= 20; page++) {
    const index = objects.length + 1
    kids.push(`${index} 0 R`)
    const title = strings.fieldTests.fixturePage(page).replaceAll('(', '\\(').replaceAll(')', '\\)')
    const lines = Array.from({ length: 24 }, (_, line) => `0 -13 Td (${strings.fieldTests.fixtureLine(line + 1)}) Tj`).join('\n')
    const content = text(`BT /F1 24 Tf 44 790 Td (${title}) Tj /F1 10 Tf ${lines} ET\n${jpeg ? 'q 420 0 0 420 90 34 cm /Im1 Do Q' : ''}`)
    objects.push(text(`<< /Type /Page /Parent 2 0 R /MediaBox [0 0 595 842] /Resources << /Font << /F1 3 0 R >> ${jpeg ? `/XObject << /Im1 ${index + 2} 0 R >>` : ''} >> /Contents ${index + 1} 0 R >>`))
    objects.push(stream('', content))
    if (jpeg) objects.push(stream('/Type /XObject /Subtype /Image /Width 1024 /Height 1024 /ColorSpace /DeviceRGB /BitsPerComponent 8 /Filter /DCTDecode', jpeg))
  }
  objects[1] = text(`<< /Type /Pages /Count 20 /Kids [${kids.join(' ')}] >>`)
  const pieces = [text('%PDF-1.7\n')]
  let length = pieces[0]!.length
  const offsets: number[] = [0]
  for (const [index, object] of objects.entries()) {
    offsets.push(length)
    const piece = join([text(`${index + 1} 0 obj\n`), object, text('\nendobj\n')])
    pieces.push(piece)
    length += piece.length
  }
  pieces.push(text(`xref\n0 ${objects.length + 1}\n0000000000 65535 f \n${offsets.slice(1).map((n) => `${String(n).padStart(10, '0')} 00000 n \n`).join('')}trailer\n<< /Size ${objects.length + 1} /Root 1 0 R >>\nstartxref\n${length}\n%%EOF\n`))
  return join(pieces)
}
