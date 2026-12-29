// The board's files, as at the board itself.
import { useEffect, useLayoutEffect, useMemo, useRef, useState } from 'preact/hooks'
import { Icon } from '@tahtapilot/assets/preact'
import type { IconName } from '@tahtapilot/assets'
import { ask, listen, tell } from '../bridge.ts'
import { NONE, called, choose, crumbs, isArchive, isFont, isPicture, join, kept, kind, left, nameOf, ownPlace, parent, pathOf, shortfall, shown, sorted, type Choice, type Clip, type Order } from '../files.ts'
import { Button, Search, State, Waiting, useParts } from '../parts.tsx'
import { attempt, confirm, say, useAsk, useBoard, useConnected, useCan } from '../state.ts'
import { date, quoted, size } from '../text.ts'
import type { Done, Found, Listing, Places, Row } from '../types.ts'
import { install, isPackage } from '../package.ts'
import { Edit } from './Edit.tsx'
import { Preview } from './Preview.tsx'
import { RightsDialog } from './RightsDialog.tsx'
import { Trash } from './Trash.tsx'

const TRASH = 'cop'
type Menu = { x: number; y: number }

// Kept while other pages are open.
let stay: { way: string[]; step: number } = { way: [], step: 0 }
let clip: Clip | null = null

export function Files() {
  const connected = useConnected()
  const places = useAsk<Places>('files.places', {}, { every: 10_000 })
  const [{ way, step }, setWay] = useState(stay)
  const at = way[step]
  useEffect(() => {
    stay = { way, step }
  }, [way, step])

  const go = (path: string) => {
    if (path !== at) setWay({ way: [...way.slice(0, step + 1), path], step: at === undefined ? 0 : step + 1 })
  }
  const first = places.data?.own[0]?.path ?? places.data?.homes[0]?.path ?? '/'
  useEffect(() => {
    if (at === undefined && places.data) setWay({ way: [first], step: 0 })
  }, [at, first, places.data])

  if (!places.data && (!connected || at === undefined)) {
    return <div className="y-fill"><Waiting error={places.error} again={places.again} /></div>
  }
  return (
    <div className="y-files">
      <PlaceList places={places.data} at={at ?? first} go={go} />
      {at === TRASH ? (
        <Trash go={go} />
      ) : (
        <Folder
          key={at}
          at={at ?? first}
          places={places.data}
          go={go}
          back={step > 0 ? () => setWay({ way, step: step - 1 }) : undefined}
          forward={step < way.length - 1 ? () => setWay({ way, step: step + 1 }) : undefined}
        />
      )}
    </div>
  )
}

function PlaceList({ places, at, go }: { places: Places | undefined; at: string; go: (path: string) => void }) {
  const place = (path: string, name: string, icon: IconName) => (
    <li key={path}>
      <button type="button" aria-current={path === at ? 'location' : undefined} onClick={() => go(path)} title={name}>
        <Icon name={icon} size={18} />
        <span>{name}</span>
      </button>
    </li>
  )
  const homes = places?.homes ?? []
  return (
    <nav className="y-places" aria-label="Yerler">
      {places && places.own.length > 0 && (
        <>
          <h2>Açık oturum</h2>
          <ul>{places.own.map((p) => place(p.path, ownPlace(p.kind)[0], ownPlace(p.kind)[1]))}</ul>
        </>
      )}
      {places && places.drives.length > 0 && (
        <>
          <h2>Takılı diskler</h2>
          <ul>{places.drives.map((d) => place(d.path, d.name, 'usb'))}</ul>
        </>
      )}
      <h2>Kullanıcılar</h2>
      <ul>{homes.map((h) => place(h.path, h.name, 'ev'))}</ul>
      <h2>Tahta</h2>
      <ul>
        {place('/', 'Tahtanın diski', 'disk')}
        {place(TRASH, 'Çöp kutusu', 'cop')}
      </ul>
    </nav>
  )
}

type FolderProps = {
  at: string
  places: Places | undefined
  go: (path: string) => void
  back: (() => void) | undefined
  forward: (() => void) | undefined
}

function Folder({ at, places, go, back, forward }: FolderProps) {
  const listing = useAsk<Listing>('files.list', { path: at }, { every: 6000 })
  const tone = useBoard((s) => s.pc.strip?.tone)
  const held = useBoard((s) => s.pc.held)
  const [order, setOrder] = useState<Order>({ by: 'name', down: false })
  const [hidden, setHidden] = useState(false)
  const [filter, setFilter] = useState('')
  const [sought, setSought] = useState('')
  const [choice, setChoice] = useState<Choice>(NONE)
  const [renaming, setRenaming] = useState<string | null>(null)
  const [menu, setMenu] = useState<Menu | null>(null)
  const [editing, setEditing] = useState<string>()
  const [rights, setRights] = useState<string>()
  const can = useCan()
  const [, redraw] = useState(0)
  const list = useRef<HTMLDivElement>(null)
  const found = useAsk<Found>('files.find', { path: at, text: sought }, { skip: !sought })

  // Files that are dropped or picked come into this folder. What kind it is
  // is not known before it was read.
  const asks = listing.data?.system ?? true
  useEffect(() => {
    tell('folder', { path: at, asks })
    return () => tell('folder', { path: null })
  }, [at, asks])
  const { again } = listing
  useEffect(() => {
    if (tone === 'done') again()
  }, [tone, again])

  const source = sought ? found.data?.rows : listing.data?.rows
  const rows = useMemo(() => sorted(shown(source ?? [], { filter: sought ? '' : filter, hidden }), order), [source, sought, filter, hidden, order])
  const keys = useMemo(() => rows.map((r) => pathOf(r, at)), [rows, at])
  useEffect(() => setChoice((now) => kept(now, keys)), [keys])
  const near = useParts(rows, `${sought} ${filter} ${hidden}`)
  const chosen = rows.filter((_, i) => choice.chosen.has(keys[i] ?? ''))
  const paths = chosen.map((r) => pathOf(r, at))
  const only = chosen.length === 1 ? chosen[0] : undefined
  const system = listing.data?.system ?? false

  const refresh = () => {
    again()
    if (sought) found.again()
  }
  const leave = () => {
    setSought('')
    setFilter('')
  }
  const open = (row: Row) => {
    if (row.folder) go(pathOf(row, at))
    else void attempt(ask('files.open', { path: pathOf(row, at) }), `“${called(row)}” tahtada açıldı.`)
  }
  /** In the system's folders a mistake can stop the board. */
  const sure = async (what: string, yes: string, { first = '', asks = system } = {}) =>
    !asks ||
    (await confirm({
      title: 'Sistem klasörü',
      text: `${first}Burada tahtanın çalışması için gereken dosyalar vardır. ${what} tahtanın açılmamasına neden olabilir.`,
      yes,
      danger: true,
    }))
  const finish = (done: Done | undefined, text: string) => {
    if (done) {
      const short = shortfall(done)
      if (short) say(short, 'failed')
      else say(text)
    }
    refresh()
  }
  const create = async (file = false) => {
    const what = file ? 'Yeni metin.txt' : 'Yeni klasör'
    if (!(await sure(file ? 'Yeni dosya oluşturmak' : 'Yeni klasör oluşturmak', 'Yine de oluştur'))) return
    leave()
    const name = await attempt(ask<string>(file ? 'files.new-file' : 'files.new', { path: at, name: what, system }))
    if (name === undefined) return
    const key = join(at, name)
    again()
    setChoice({ chosen: new Set([key]), anchor: key, focus: key })
    setRenaming(key)
  }
  const rename = async (row: Row, name: string) => {
    setRenaming(null)
    list.current?.focus()
    const from = pathOf(row, at)
    if (!name.trim() || name === row.name) return
    if (!(await sure('Yeniden adlandırmak', 'Yine de adlandır', { first: `“${row.name}” öğesinin adı “${name}” olacak. ` }))) return
    if ((await attempt(ask('files.rename', { path: from, name, system }))) === undefined) return
    const key = join(parent(from) ?? '/', name)
    setChoice({ chosen: new Set([key]), anchor: key, focus: key })
    refresh()
  }
  const archive = async (what: 'pack' | 'unpack') => {
    const [first] = paths
    if (!first || sought || !(await sure('Arşiv oluşturmak ya da açmak', 'Yine de yap'))) return
    say(what === 'pack' ? 'Zip dosyası hazırlanıyor.' : 'Arşiv açılıyor.', 'busy')
    const name = await attempt(ask<string>(`files.${what}`, { ...(what === 'pack' ? { paths } : { path: first }), system }))
    if (name === undefined) return
    say(`“${name}” hazır.`)
    const key = join(at, name)
    again()
    setChoice({ chosen: new Set([key]), anchor: key, focus: key })
  }
  const font = async (path: string | undefined) => {
    const family = await attempt(ask<string>('look.font-add', { path }))
    if (family !== undefined) say(`“${family}” kuruldu. Açık programlar onu yeniden açılınca görür.`)
  }
  const take = (cut: boolean) => {
    if (!paths.length) return
    clip = { paths, cut, system }
    redraw((n) => n + 1)
    say(`${quoted(chosen.map(called))} ${cut ? 'taşınmak' : 'kopyalanmak'} üzere alındı. Gideceği klasörü açıp “Yapıştır”a basın.`)
  }
  const paste = async () => {
    const held = clip
    if (!held) return
    const { paths: from, cut } = held
    const what = quoted(from.map(nameOf))
    // Taking something away from there is as bad as putting it there.
    const asks = system || (cut && held.system)
    const first = `${what} ${cut ? 'taşınacak' : 'kopyalanacak'}. `
    if (!(await sure(cut ? 'Taşımak' : 'Kopyalamak', 'Yine de yapıştır', { first, asks }))) return
    if (cut) clip = null
    leave()
    const slow = setTimeout(() => say(`${what} ${cut ? 'taşınıyor' : 'kopyalanıyor'}.`, 'busy'), 600)
    const done = await attempt(ask<Done>(cut ? 'files.move' : 'files.copy', { paths: from, to: at, system: asks }))
    clearTimeout(slow)
    // Something else may have been taken meanwhile.
    clip ??= left(held, done)
    redraw((n) => n + 1)
    finish(done, `${what} ${cut ? 'taşındı' : 'kopyalandı'}.`)
  }
  const remove = async () => {
    if (!paths.length) return
    const what = quoted(chosen.map(called))
    const yes = system
      ? await sure('Silmek', 'Yine de sil', { first: `${what} tahtanın çöp kutusuna taşınacak. ` })
      : await confirm({ title: 'Çöp kutusuna taşınsın mı?', text: `${what} tahtanın çöp kutusuna taşınır; oradan geri konabilir.`, yes: 'Çöp kutusuna taşı', danger: true })
    if (!yes) return
    finish(await attempt(ask<Done>('files.trash', { paths, system })), `${what} çöp kutusuna taşındı.`)
  }
  const download = () => tell('download', { paths })
  const dropped = useRef(async () => {})
  dropped.current = async () => tell('drop', { go: await sure('Buraya dosya göndermek', 'Yine de gönder', { asks }) })
  useEffect(() => listen((what) => { if (what === 'dropped') void dropped.current() }), [])
  const upload = async (folders: boolean) => {
    if (await sure('Buraya dosya göndermek', 'Yine de gönder')) tell('upload', { folders })
  }

  const keyDown = (e: KeyboardEvent) => {
    const on = e.target
    if (on instanceof HTMLInputElement && on.type !== 'checkbox') return
    // A button does its own work; marked text is copied as text.
    if (on instanceof HTMLButtonElement && ['Enter', ' '].includes(e.key)) return
    if (e.ctrlKey && e.key.toLowerCase() === 'c' && getSelection()?.isCollapsed === false) return
    const here = keys.indexOf(choice.focus ?? '')
    const move = (to: number) => {
      const key = keys[Math.min(keys.length - 1, Math.max(0, to))]
      if (key === undefined) return
      setChoice(choose(keys, choice, key, { reach: e.shiftKey }))
      list.current?.querySelector(`[data-key="${CSS.escape(key)}"]`)?.scrollIntoView({ block: 'nearest' })
    }
    const focused = rows[here]
    const acts: Record<string, () => void> = {
      ArrowDown: () => move(here + 1),
      ArrowUp: () => move(here < 0 ? 0 : here - 1),
      PageDown: () => move(here + 12),
      PageUp: () => move(here - 12),
      Home: () => move(0),
      End: () => move(keys.length - 1),
      Enter: () => focused && open(focused),
      Backspace: () => parent(at) && go(parent(at) ?? '/'),
      Delete: () => void remove(),
      F2: () => paths.length === 1 && setRenaming(paths[0] ?? null),
      F5: refresh,
      Escape: () => (sought ? leave() : setChoice(NONE)),
    }
    const withCtrl: Record<string, () => void> = {
      a: () => setChoice({ chosen: new Set(keys), anchor: choice.anchor, focus: choice.focus }),
      c: () => take(false),
      x: () => take(true),
      v: () => void paste(),
    }
    const act = e.ctrlKey ? withCtrl[e.key.toLowerCase()] : acts[e.key]
    if (act) {
      e.preventDefault()
      act()
    } else if (!e.ctrlKey && !e.altKey && e.key.length === 1 && e.key !== ' ') {
      // A letter goes to the next name that begins with it.
      const letter = e.key.toLocaleLowerCase('tr-TR')
      const after = [...rows.keys()].map((i) => (here + 1 + i) % rows.length)
      const next = after.find((i) => called(rows[i] as Row).toLocaleLowerCase('tr-TR').startsWith(letter))
      if (next !== undefined) move(next)
    }
  }
  const click = (e: MouseEvent, key: string) => {
    if (e.detail > 1) return
    setChoice(choose(keys, choice, key, { add: e.ctrlKey, reach: e.shiftKey }))
  }
  const showMenu = (e: MouseEvent, key?: string) => {
    e.preventDefault()
    e.stopPropagation()
    if (key === undefined) setChoice(NONE)
    else if (!choice.chosen.has(key)) setChoice(choose(keys, choice, key, {}))
    setMenu({ x: e.clientX, y: e.clientY })
  }

  const none = !chosen.length
  const items: MenuItem[] = none
    ? [
        { label: 'Yapıştır', icon: 'kopya', act: () => void paste(), off: !clip },
        { label: 'Yeni klasör', icon: 'klasor', act: () => void create() },
        { label: 'Yeni metin dosyası', icon: 'dosya', act: () => void create(true) },
        { label: 'Bilgisayardan dosya gönder', icon: 'gonder', act: () => void upload(false) },
        { label: 'Bilgisayardan klasör gönder', icon: 'gonder', act: () => void upload(true) },
        { label: hidden ? 'Gizli dosyaları gizle' : 'Gizli dosyaları göster', icon: 'dosya', act: () => setHidden(!hidden) },
        { label: 'Yenile', icon: 'guncelleme', act: refresh },
      ]
    : [
        { label: only?.folder ? 'Aç' : 'Tahtada aç', icon: only?.folder ? 'klasor' : 'tahta', act: () => only && open(only), off: !only },
        ...(only && !only.folder && isPackage(only.name) && can('packages.install-file') ? [{ label: 'Tahtaya kur', icon: 'programlar' as const, act: () => void (paths[0] && install(paths[0])) }] : []),
        ...(only && !only.folder && isPicture(only.name) && can('look.wallpaper') ? [{ label: 'Duvar kâğıdı yap', icon: 'gorsel' as const, act: () => void attempt(ask('look.wallpaper', { path: paths[0] }), `“${called(only)}” duvar kâğıdı oldu.`) }] : []),
        ...(only && !only.folder && isFont(only.name) && can('look.font-add') ? [{ label: 'Yazı tipini kur', icon: 'duzenle' as const, act: () => void font(paths[0]) }] : []),
        { label: 'Bilgisayara indir', icon: 'indir', act: download },
        { label: 'Kopyala', icon: 'kopya', act: () => take(false) },
        { label: 'Kes', icon: 'sonraki', act: () => take(true) },
        { label: 'Yeniden adlandır', icon: 'duzenle', act: () => setRenaming(paths[0] ?? null), off: !only },
        ...(only && !only.folder ? [{ label: 'Metni düzenle', icon: 'duzenle' as const, act: () => setEditing(paths[0]) }] : []),
        ...(sought || !can('files.pack') ? [] : [{ label: 'Zip olarak sıkıştır', icon: 'programlar' as const, act: () => void archive('pack') }]),
        ...(only && !only.folder && !sought && isArchive(only.name) && can('files.unpack') ? [{ label: 'Arşivi buraya aç', icon: 'klasor' as const, act: () => void archive('unpack') }] : []),
        ...(can('files.rights') ? [{ label: 'İzinler ve sahibi', icon: 'kullanici' as const, act: () => setRights(paths[0]), off: !only || only.link }] : []),
        { label: 'Sil', icon: 'cop', act: () => void remove(), danger: true },
      ]
  const heading = (by: Order['by'], label: string) => (
    <span role="columnheader" aria-sort={order.by === by ? (order.down ? 'descending' : 'ascending') : 'none'}>
      <button type="button" onClick={() => setOrder({ by, down: order.by === by && !order.down })}>
        {label}
        {order.by === by && <Icon name="yukari" size={14} {...(order.down ? { className: 'y-turned' } : {})} />}
      </button>
    </span>
  )
  const way = crumbs(at, places)
  const asked = sought ? found : listing
  const total = chosen.reduce((sum, r) => sum + (r.size ?? 0), 0)
  return (
    <div className="y-folder" onKeyDown={keyDown}>
      <div className="y-way">
        <Button icon="onceki" kind="plain" className="y-way__direction" title="Geri" aria-label="Geri" disabled={!back} onClick={back} />
        <Button icon="sonraki" kind="plain" className="y-way__direction" title="İleri" aria-label="İleri" disabled={!forward} onClick={forward} />
        <Button icon="yukari" kind="plain" title="Üst klasör" aria-label="Üst klasör" disabled={at === '/'} onClick={() => go(parent(at) ?? '/')} />
        <ol className="y-crumbs" aria-label="Bulunduğunuz klasör">
          {way.map((c, i) => (
            <li key={c.path}>
              <button type="button" aria-current={i === way.length - 1 ? 'page' : undefined} onClick={() => (sought ? leave() : go(c.path))}>{c.name}</button>
            </li>
          ))}
        </ol>
        <form
          className="y-way__search"
          onSubmit={(e) => {
            e.preventDefault()
            setSought(filter.trim())
          }}
        >
          <Search value={filter} label="Bu klasörde ara" onChange={(v) => { setFilter(v); if (!v) setSought('') }} />
        </form>
      </div>
      <div className="y-tools" role="toolbar" aria-label="Dosya işlemleri">
        <Button kind="main" icon="gonder" onClick={() => void upload(false)}>Dosya gönder</Button>
        <Button icon="klasor" title="Yeni klasör" aria-label="Yeni klasör" onClick={() => void create()}><span className="y-wide">Yeni klasör</span></Button>
        <Button icon="kopya" disabled={!clip} onClick={() => void paste()}>Yapıştır</Button>
        <span className="y-tools__gap" />
        <Button icon="indir" disabled={none} title="İndir" aria-label="İndir" onClick={download}><span className="y-wide">İndir</span></Button>
        <Button icon="kopya" disabled={none} onClick={() => take(false)}>Kopyala</Button>
        <Button icon="duzenle" disabled={!only} title="Yeniden adlandır" aria-label="Yeniden adlandır" onClick={() => setRenaming(paths[0] ?? null)} />
        <Button icon="cop" kind="danger" disabled={none} title="Sil" aria-label="Sil" onClick={() => void remove()} />
      </div>
      {system && (
        <p key="system" className="y-warning"><Icon name="uyari" size={18} />Tahtanın sistem klasöründesiniz. Buradaki dosyaları değiştirmek tahtayı bozabilir.</p>
      )}
      {filter && !sought && (
        <p key="filter" className="y-hint">
          Yalnız bu klasördeki adlar gösteriliyor.
          <button type="button" className="y-link" onClick={() => setSought(filter.trim())}>Alt klasörlerde de ara</button>
        </p>
      )}
      {sought && (
        <p key="sought" className="y-hint">
          {found.busy && !found.data ? `“${sought}” alt klasörlerde aranıyor.` : `“${sought}” için alt klasörlerde ${rows.length} sonuç.${found.data?.more ? ' Daha çok sonuç var; aramayı daraltın.' : ''}`}
          <button type="button" className="y-link" onClick={leave}>Aramayı kapat</button>
        </p>
      )}
      <div className="y-folder__rest">
        <div className="y-list" role="grid" aria-label={way.at(-1)?.name} aria-multiselectable ref={list} tabIndex={0} onClick={(e) => e.target === e.currentTarget && setChoice(NONE)} onContextMenu={(e) => showMenu(e)}>
          <div className="y-list__head" role="row">
            <span />
            {heading('name', 'Ad')}
            {sought ? <span>Bulunduğu klasör</span> : heading('kind', 'Tür')}
            {heading('size', 'Boyut')}
            {heading('changed', 'Değiştirilme')}
          </div>
          {!source ? (
            <Waiting error={asked.error} again={asked.again} text={sought ? 'Aranıyor' : 'Klasör açılıyor'} />
          ) : !rows.length ? (
            <State icon={filter ? 'arama' : 'klasor'} title={filter ? 'Eşleşen dosya yok' : 'Bu klasör boş'} {...(filter ? {} : { text: 'Bilgisayarınızdan dosya sürükleyip buraya bırakabilirsiniz.' })} />
          ) : (
            near.map((row, i) => {
              const key = keys[i] ?? ''
              const what = kind(row)
              const isChosen = choice.chosen.has(key)
              return (
                <div
                  key={key}
                  data-key={key}
                  role="row"
                  aria-selected={isChosen}
                  className={['y-row', choice.focus === key && 'is-focus', clip?.cut && clip.paths.includes(key) && 'is-cut'].filter(Boolean).join(' ')}
                  onClick={(e) => click(e, key)}
                  onDblClick={() => renaming !== key && open(row)}
                  onContextMenu={(e) => showMenu(e, key)}
                >
                  <input
                    type="checkbox"
                    tabIndex={-1}
                    checked={isChosen}
                    aria-label={`${row.name} seç`}
                    onClick={(e) => e.stopPropagation()}
                    onDblClick={(e) => e.stopPropagation()}
                    onChange={() => setChoice(choose(keys, choice, key, { add: true }))}
                  />
                  <span className="y-row__name">
                    <Icon name={what.icon} size={20} className={row.folder ? 'is-folder' : 'is-file'} />
                    {renaming === key ? <NameField row={row} done={(name) => void rename(row, name)} /> : <span title={row.name}>{called(row)}</span>}
                  </span>
                  <span className="y-muted" title={row.in}>{sought ? nameOf(row.in ?? at) || '/' : what.name}</span>
                  <span className="y-row__size">{size(row.size)}</span>
                  <span className="y-muted">{row.changed ? date(new Date(row.changed * 1000)) : ''}</span>
                </div>
              )
            })
          )}
        </div>
        <Preview row={only} path={paths[0]} open={open} download={download} edit={() => setEditing(paths[0])} />
      </div>
      <footer className="y-foot">
        {chosen.length ? `${chosen.length} öğe seçildi${total ? `, ${size(total)}` : ''}` : `${rows.length} öğe`}
        {listing.data?.more && !sought && ' · Klasörde daha çok dosya var; aramayı kullanın.'}
      </footer>
      {held && <div className="y-drop"><Icon name="gonder" size={34} /><strong>“{way.at(-1)?.name}” klasörüne göndermek için bırakın</strong></div>}
      {editing && <Edit key={editing} path={editing} close={() => { setEditing(undefined); refresh() }} />}
      {rights && <RightsDialog key={rights} path={rights} system={system || (!!sought && !/^\/(home|media|mnt|tmp|srv)\//.test(rights))} close={(changed) => { setRights(undefined); if (changed) refresh() }} />}
      {menu && <ContextMenu at={menu} items={items} close={() => { setMenu(null); list.current?.focus() }} />}
    </div>
  )
}

function NameField({ row, done }: { row: Row; done: (name: string) => void }) {
  const field = useRef<HTMLInputElement>(null)
  const over = useRef(false)
  // The list is read anew while somebody types.
  const first = useRef(row)
  const end = (name: string) => {
    if (over.current) return
    over.current = true
    done(name)
  }
  useLayoutEffect(() => {
    const { folder, name } = first.current
    const dot = folder ? -1 : name.lastIndexOf('.')
    field.current?.focus()
    field.current?.setSelectionRange(0, dot > 0 ? dot : name.length)
    // A field that is taken away loses the focus too; that renames nothing.
    return () => {
      over.current = true
    }
  }, [])
  return (
    <input
      ref={field}
      className="y-field"
      defaultValue={row.name}
      aria-label="Yeni ad"
      spellcheck={false}
      onClick={(e) => e.stopPropagation()}
      onBlur={(e) => end(e.currentTarget.value)}
      onKeyDown={(e) => {
        e.stopPropagation()
        if (e.key === 'Enter') end(e.currentTarget.value)
        if (e.key === 'Escape') end(row.name)
      }}
    />
  )
}

type MenuItem = { label: string; icon: IconName; act: () => void; off?: boolean; danger?: boolean }

function ContextMenu({ at, items, close }: { at: Menu; items: MenuItem[]; close: () => void }) {
  const menu = useRef<HTMLDivElement>(null)
  const [place, setPlace] = useState(at)
  useLayoutEffect(() => {
    const box = menu.current?.getBoundingClientRect()
    if (box) setPlace({ x: Math.min(at.x, innerWidth - box.width - 8), y: Math.min(at.y, innerHeight - box.height - 8) })
    menu.current?.querySelector<HTMLButtonElement>('button:enabled')?.focus()
  }, [at])
  const keyDown = (e: KeyboardEvent) => {
    e.stopPropagation()
    if (e.key === 'Escape' || e.key === 'Tab') {
      e.preventDefault()
      close()
    }
    const step = { ArrowDown: 1, ArrowUp: -1 }[e.key]
    if (!step) return
    e.preventDefault()
    const all = [...(menu.current?.querySelectorAll<HTMLButtonElement>('button:enabled') ?? [])]
    all.at((all.indexOf(document.activeElement as HTMLButtonElement) + step) % all.length)?.focus()
  }
  return (
    <div className="y-veil" onMouseDown={close} onContextMenu={(e) => { e.preventDefault(); close() }}>
      <div ref={menu} className="y-menu" role="menu" style={{ left: `${place.x}px`, top: `${place.y}px` }} onMouseDown={(e) => e.stopPropagation()} onKeyDown={keyDown}>
        {items.map((i) => (
          <button key={i.label} type="button" role="menuitem" disabled={i.off} className={i.danger ? 'is-danger' : ''} onClick={() => { close(); i.act() }}>
            <Icon name={i.icon} size={18} />
            {i.label}
          </button>
        ))}
      </div>
    </div>
  )
}
