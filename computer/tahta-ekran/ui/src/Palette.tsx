// The command line over every page: what is written is looked for among the
// pages, what is on them, what can be done and the board's programs.
import { useLayoutEffect, useMemo, useRef, useState } from 'preact/hooks'
import { Icon } from '@tahtapilot/assets/preact'
import { ask, tell } from './bridge.ts'
import { address, find, places, plain, type Command } from './commands.ts'
import { has, useHere } from './pages.ts'
import { lock, restart, shot, unlock } from './power.ts'
import { attempt, useAsk, useBoard, useCan } from './state.ts'
import { run as runScene } from './scenes.ts'
import type { Program, Scene } from './types.ts'

export function Palette({ close }: { close: () => void }) {
  const { go, show, type, boards } = useHere()
  const now = useBoard((s) => s.pc.board.id)
  const others = useBoard((s) => s.pc.boards)
  const desktop = useBoard((s) => s.status?.desktop.state)
  const said = useBoard((s) => s.status?.pages?.join(' '))
  const can = useCan()
  const programs = useAsk<Program[]>('programs.list')
  const scenes = useAsk<Scene[]>('scene.get')
  const names = useBoard((s) => s.names)
  const [typed, setTyped] = useState('')
  const [at, setAt] = useState(0)
  const dialog = useRef<HTMLDialogElement>(null)
  useLayoutEffect(() => dialog.current?.showModal(), [])

  const all = useMemo((): Command[] => [
    { title: 'Canlı ekranı aç', about: 'Fare ve klavye tahtada çalışır', icon: 'tahta', words: 'uzaktan görüntü', run: () => go('screen') },
    desktop === 'locked'
      ? { title: 'Kilidi aç', about: 'Tahtanın ekranı', icon: 'kilit', words: 'ekran', run: unlock }
      : { title: 'Ekranı kilitle', about: 'Programlar açık kalır', icon: 'kilit', words: 'tahta', run: lock },
    { title: 'Dosya gönder', about: 'Bilgisayardan tahtaya', icon: 'gonder', words: 'yükle aktar', run: () => tell('upload', { folders: false }) },
    { title: 'Klasör gönder', about: 'Bilgisayardan tahtaya', icon: 'klasor', words: 'yükle aktar', run: () => tell('upload', { folders: true }) },
    { title: 'Tahtada mesaj göster', about: 'Sınıftakilerin göreceği bildirim', icon: 'mesaj', words: 'duyuru not yaz', run: () => show({ what: 'message', text: '' }) },
    { title: 'Tahtada web sayfası aç', about: 'Tahtanın tarayıcısında', icon: 'dunya', words: 'internet site adres', run: () => show({ what: 'page', text: '' }) },
    { title: 'Ekran görüntüsünü kaydet', about: 'Bilgisayarın Resimler klasörüne', icon: 'kamera', words: 'fotoğraf', run: shot },
    { title: 'Tahtayı yeniden başlat', about: 'Önce onay sorulur', icon: 'sifirla', words: 'restart', run: () => void restart() },
    ...(has(said?.split(' '), 'tasks') ? [{ title: 'Temizliği şimdi yap', about: 'Gereksiz dosyalar silinir', icon: 'cop', words: 'yer aç', run: () => void attempt(ask('tasks.run', { name: 'clean' }), 'Temizlik başladı.') } satisfies Command] : []),
    ...(scenes.data ?? []).map((s): Command => ({ title: s.name, about: 'Senaryoyu çalıştır', icon: 'devam', words: 'senaryo', run: () => void runScene(s, names) })),
    ...places(go, said?.split(' '), can),
    { title: 'Tahta değiştir ya da ekle', about: 'Yönettiğiniz tahtalar', icon: 'tahta', words: 'başka sınıf yeni tahta listesi', run: boards },
    ...others.filter((b) => b.id !== now).map((b): Command => ({ title: b.name, about: 'Bu tahtaya geç', icon: 'tahta', words: 'tahta sınıf', run: () => tell('boards.open', { id: b.id }) })),
    ...(programs.data ?? []).map((p): Command => ({ title: p.name, about: 'Programı tahtada aç', icon: 'pencere', words: 'aç başlat', run: () => void attempt(ask('programs.open', { id: p.id }), `“${p.name}” tahtada açılıyor.`) })),
  ], [desktop, said, can, programs.data, scenes.data, names, go, show, boards, now, others])

  const command = typed.startsWith('>') ? plain(typed.slice(1)) : null
  const page = address(typed)
  const text = plain(typed)
  const found: Command[] = command !== null
    ? [{ title: command || 'Komutu yazın', about: 'Terminale yazılır, Enter ile siz çalıştırırsınız', icon: 'terminal', run: () => command ? type(command) : go('terminal') }]
    : [
        ...(page ? [{ title: page, about: 'Tahtanın tarayıcısında aç', icon: 'dunya', run: () => void attempt(ask('show.page', { address: page }), 'Sayfa tahtada açılıyor.') } satisfies Command] : []),
        ...find(all, typed),
        ...(text.length > 2 && !page ? [{ title: `“${text}”`, about: 'Tahtada mesaj olarak göster', icon: 'mesaj', run: () => show({ what: 'message', text }) } satisfies Command] : []),
      ]
  const chosen = Math.min(at, found.length - 1)
  useLayoutEffect(() => document.getElementById(`found-${chosen}`)?.scrollIntoView({ block: 'nearest' }), [chosen])
  const run = (one: Command | undefined) => {
    if (!one) return
    // First closed: what it opens may be a dialog too.
    dialog.current?.close()
    one.run()
  }
  const keyDown = (e: KeyboardEvent) => {
    const step = { ArrowDown: 1, ArrowUp: -1 }[e.key]
    if (step) setAt((chosen + step + found.length) % Math.max(1, found.length))
    // Held down, it would also answer the dialog that opens.
    else if (e.key === 'Enter') {
      if (!e.repeat) run(found[chosen])
    }
    else return
    e.preventDefault()
  }
  return (
    <dialog ref={dialog} className="y-palette" aria-label="Ara ya da komut ver" onClose={close} onMouseDown={(e) => e.target === dialog.current && dialog.current?.close()}>
      <label className="y-palette__line">
        <Icon name="arama" size={19} />
        <input
          autofocus role="combobox" aria-expanded aria-controls="found" aria-activedescendant={chosen >= 0 ? `found-${chosen}` : undefined}
          value={typed} placeholder="Ne yapmak istiyorsunuz?" aria-label="Ne yapmak istiyorsunuz?" spellcheck={false} autocomplete="off"
          onInput={(e) => { setTyped(e.currentTarget.value); setAt(0) }} onKeyDown={keyDown}
        />
      </label>
      <ul id="found" role="listbox" aria-label="Bulunanlar">
        {found.map((c, i) => (
          <li key={`${c.about} ${c.title}`} id={`found-${i}`} role="option" aria-selected={i === chosen} onMouseMove={() => i !== chosen && setAt(i)} onClick={() => run(c)}>
            <Icon name={c.icon} size={18} />
            <strong>{c.title}</strong>
            <small>{c.about}</small>
          </li>
        ))}
      </ul>
      <p className="y-palette__foot"><span><kbd>↑</kbd><kbd>↓</kbd> seç</span><span><kbd>Enter</kbd> yap</span><span><kbd>Esc</kbd> kapat</span><span><kbd>&gt;</kbd> ile başlayan yazı terminale gider</span></p>
    </dialog>
  )
}
