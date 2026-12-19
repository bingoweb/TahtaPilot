// The chosen file, beside the list.
import { useEffect, useState } from 'preact/hooks'
import { Icon } from '@tahtapilot/assets/preact'
import { ask } from '../bridge.ts'
import { called, kind } from '../files.ts'
import { install, isPackage } from '../package.ts'
import { Button } from '../parts.tsx'
import { attempt, useAsk } from '../state.ts'
import { date, size } from '../text.ts'
import type { Look, Row } from '../types.ts'

type Props = { row: Row | undefined; path: string | undefined; open: (row: Row) => void; download: () => void; edit: () => void }

export function Preview({ row, path, open, download, edit }: Props) {
  // Only after the choice has rested: the arrow keys pass many files.
  const [rested, setRested] = useState<string>()
  useEffect(() => {
    const timer = setTimeout(() => setRested(path), 250)
    return () => clearTimeout(timer)
  }, [path])
  const look = useAsk<Look>('files.read', { path: rested }, { skip: !row || row.folder || rested !== path })
  const [whole, setWhole] = useState<{ path: string; bytes: number | null }>()
  if (!row || !path) {
    return (
      <aside className="y-preview" aria-label="Önizleme">
        <p className="y-preview__none">Ayrıntılarını ve önizlemesini görmek için bir dosya seçin.</p>
      </aside>
    )
  }
  const measure = async () => {
    const bytes = await attempt(ask<number | null>('files.size', { paths: [path] }))
    if (bytes !== undefined) setWhole({ path, bytes })
  }
  const what = kind(row)
  const shown = look.data
  return (
    <aside className="y-preview" aria-label="Önizleme">
      <div className="y-preview__picture">
        {shown?.kind === 'picture' ? <img src={`data:${shown.type};base64,${shown.data}`} alt="" />
        : shown?.kind === 'text' && shown.text ? <pre>{shown.text}{shown.cut && '\n…'}</pre>
        : <Icon name={what.icon} size={56} />}
      </div>
      <h2>{called(row)}</h2>
      <dl>
        <div><dt>Tür</dt><dd>{what.name}{row.link && ' (bağlantı)'}</dd></div>
        <div>
          <dt>Boyut</dt>
          <dd>
            {!row.folder ? size(row.size)
            : whole?.path === path ? size(whole.bytes) || 'Ölçülemedi'
            : <button type="button" className="y-link" onClick={() => void measure()}>Hesapla</button>}
          </dd>
        </div>
        {row.changed > 0 && <div><dt>Değiştirilme</dt><dd>{date(new Date(row.changed * 1000))}</dd></div>}
      </dl>
      <div className="y-preview__acts">
        {!row.folder && isPackage(row.name) && <Button kind="main" icon="programlar" onClick={() => void install(path)}>Tahtaya kur</Button>}
        <Button kind={!row.folder && isPackage(row.name) ? 'quiet' : 'main'} icon={row.folder ? 'klasor' : 'tahta'} onClick={() => open(row)}>{row.folder ? 'Klasörü aç' : 'Tahtada aç'}</Button>
        {shown?.kind === 'text' && <Button icon="duzenle" onClick={edit}>Metni düzenle</Button>}
        <Button icon="indir" onClick={download}>Bilgisayara indir</Button>
      </div>
    </aside>
  )
}
