import { useEffect, useMemo, useRef, useState } from 'react'
import { HubConnectionBuilder, HubConnectionState } from '@microsoft/signalr'
import './App.css'

const gatewayUrl = import.meta.env.VITE_GATEWAY_URL ?? window.location.origin

type SessionInfo = {
  sessionId: string
  schoolName: string
  boardName: string
  expiresAtUtc: string
}

function App() {
  const params = new URLSearchParams(window.location.search)
  const relayRoom = params.get('relay')
  const [session, setSession] = useState<SessionInfo | null>(null)
  const [status, setStatus] = useState(() => relayRoom ? 'Tahtaya relay üzerinden bağlanıyor…' : 'Tahtaya bağlanmaya hazır')
  const [manualCode, setManualCode] = useState('')
  const [shareOpen, setShareOpen] = useState(false)
  const [scoreOpen, setScoreOpen] = useState(false)
  const [shareLink, setShareLink] = useState('')
  const [shareFile, setShareFile] = useState<File | null>(null)
  const relaySocket = useRef<WebSocket | null>(null)

  const connection = useMemo(
    () =>
      new HubConnectionBuilder()
        .withUrl(`${gatewayUrl}/hubs/board`)
        .withAutomaticReconnect()
        .build(),
    [],
  )

  const connect = async () => {
    setStatus('Tahta bulunuyor…')
    if (!/^\d{6}$/.test(manualCode)) {
      setStatus('6 haneli eşleştirme kodunu gir')
      return
    }

    const response = await fetch(`${gatewayUrl}/api/pair/code/${manualCode}`)
    if (!response.ok) throw new Error('Eşleştirme kodu geçersiz veya süresi dolmuş')

    const info = (await response.json()) as SessionInfo
    setSession(info)

    if (connection.state === HubConnectionState.Disconnected) {
      await connection.start()
    }
    await connection.invoke('JoinSession', info.sessionId)
    setStatus(`${info.boardName} bağlı`)
  }

  useEffect(() => {
    const requestedSession = new URLSearchParams(window.location.search).get('session')
    if (relayRoom || !requestedSession) return

    let cancelled = false

    void (async () => {
      try {
        const response = await fetch(`${gatewayUrl}/api/pair/${encodeURIComponent(requestedSession)}`)
        if (!response.ok) throw new Error('Oturum alınamadı')

        const info = (await response.json()) as SessionInfo
        if (cancelled) return

        setSession(info)
        if (connection.state === HubConnectionState.Disconnected) {
          await connection.start()
        }
        await connection.invoke('JoinSession', info.sessionId)

        if (!cancelled) setStatus(`${info.boardName} bağlı`)
      } catch (error: unknown) {
        if (!cancelled) {
          setStatus(error instanceof Error ? error.message : 'Bağlantı kurulamadı')
        }
      }
    })()

    return () => {
      cancelled = true
    }
  }, [connection, relayRoom])

  useEffect(() => {
    if (!relayRoom) return

    const scheme = window.location.protocol === 'https:' ? 'wss:' : 'ws:'
    const socket = new WebSocket(`${scheme}//${window.location.host}/relay/${encodeURIComponent(relayRoom)}?role=controller&protocol=1`)
    relaySocket.current = socket

    socket.addEventListener('message', (event) => {
      try {
        const message = JSON.parse(String(event.data)) as {
          kind?: string
          boardOnline?: boolean
          payload?: { online?: boolean; accepted?: boolean; error?: string }
        }

        if (message.kind === 'ready') {
          setStatus(message.boardOnline ? 'Tahta relay üzerinden bağlı' : 'Tahta bekleniyor…')
        } else if (message.kind === 'board-status' && message.payload?.online) {
          setStatus('Tahta relay üzerinden bağlı')
        } else if (message.kind === 'ack') {
          setStatus(message.payload?.accepted === false
            ? message.payload.error ?? 'Komut tahtaya ulaştırılamadı'
            : 'Komut tahtaya ulaştı ✓')
        }
      } catch {
        setStatus('Relay yanıtı okunamadı')
      }
    })

    socket.addEventListener('error', () => setStatus('Relay bağlantısı kurulamadı'))
    socket.addEventListener('close', () => {
      if (relaySocket.current === socket) {
        relaySocket.current = null
        setStatus('Tahta bağlantısı kesildi')
      }
    })

    return () => {
      relaySocket.current = null
      socket.close()
    }
  }, [relayRoom])

  const send = async (type: string, payload?: string) => {
    if (relayRoom) {
      const socket = relaySocket.current
      if (!socket || socket.readyState !== WebSocket.OPEN) {
        setStatus('Relay bağlantısı hazır değil')
        return
      }

      socket.send(JSON.stringify({
        kind: 'command',
        requestId: crypto.randomUUID(),
        command: { type, payload },
      }))
      setStatus('Komut gönderildi…')
      return
    }

    if (!session || connection.state !== HubConnectionState.Connected) {
      setStatus('Önce tahtaya bağlan')
      return
    }

    await connection.invoke('SendCommand', session.sessionId, { type, payload })
    setStatus('Komut gönderildi ✓')
  }

  const sendLink = async () => {
    let url: URL
    try {
      url = new URL(shareLink)
    } catch {
      setStatus('Geçerli bir bağlantı gir')
      return
    }

    if (url.protocol !== 'http:' && url.protocol !== 'https:') {
      setStatus('Yalnız http/https bağlantıları desteklenir')
      return
    }

    if (relayRoom) {
      await send('share-link', url.toString())
      setShareLink('')
      return
    }

    if (!session) {
      setStatus('Önce tahtaya bağlan')
      return
    }

    const response = await fetch(`${gatewayUrl}/api/share/link`, {
      method: 'POST',
      headers: { 'Content-Type': 'application/json' },
      body: JSON.stringify({ sessionId: session.sessionId, url: url.toString() }),
    })

    if (!response.ok) {
      setStatus('Bağlantı gönderilemedi')
      return
    }

    setShareLink('')
    setStatus('Bağlantı tahtaya gönderildi ✓')
  }

  const sendFile = async () => {
    if (relayRoom) {
      if (!shareFile) {
        setStatus('Göndermek için dosya seç')
        return
      }

      const socket = relaySocket.current
      if (!socket || socket.readyState !== WebSocket.OPEN) {
        setStatus('Relay bağlantısı hazır değil')
        return
      }

      const form = new FormData()
      form.append('file', shareFile)
      setStatus('Dosya relay üzerinden yükleniyor…')

      const response = await fetch(`/api/relay/${encodeURIComponent(relayRoom)}/file`, {
        method: 'POST',
        body: form,
      })

      if (!response.ok) {
        const result = await response.json().catch(() => null) as { error?: string } | null
        setStatus(result?.error ?? 'Uzak dosya gönderilemedi')
        return
      }

      setShareFile(null)
      setStatus('Dosya tahtaya iletiliyor…')
      return
    }

    if (!session || !shareFile) {
      setStatus(session ? 'Göndermek için dosya seç' : 'Önce tahtaya bağlan')
      return
    }

    const form = new FormData()
    form.append('file', shareFile)

    const response = await fetch(`${gatewayUrl}/api/share/file?sessionId=${encodeURIComponent(session.sessionId)}`, {
      method: 'POST',
      body: form,
    })

    if (!response.ok) {
      const result = await response.json().catch(() => null) as { error?: string } | null
      setStatus(result?.error ?? 'Dosya gönderilemedi')
      return
    }

    setShareFile(null)
    setStatus('Dosya tahtaya gönderildi ✓')
  }

  return (
    <main className="app-shell">
      <header className="brand-row">
        <div className="monogram">SS</div>
        <div>
          <p className="eyebrow">ŞAHİN SEVİN İLKOKULU</p>
          <h1>TahtaPilot</h1>
        </div>
      </header>

      <section className="status-card">
        <div>
          <p className="eyebrow">DURUM</p>
          <strong>{status}</strong>
          {session && <span>{session.boardName}</span>}
        </div>
        {!relayRoom && !session && (
          <input
            className="pairing-input"
            inputMode="numeric"
            maxLength={6}
            pattern="[0-9]*"
            placeholder="6 haneli kod"
            value={manualCode}
            onChange={(event) => setManualCode(event.target.value.replace(/\D/g, '').slice(0, 6))}
            aria-label="Eşleştirme kodu"
          />
        )}
        {!relayRoom && (
          <button className="primary" type="button" onClick={() => void connect()}>
            {session ? 'Yeniden bağlan' : 'Tahtaya bağlan'}
          </button>
        )}
      </section>

      <section className="grid">
        <button onClick={() => void send('attention', 'Bana bakın')}>Dikkat modu<span>Bana bakın ekranı</span></button>
        <button onClick={() => void send('timer', '05:00')}>5 dk sayaç<span>Hızlı başlat</span></button>
        <button onClick={() => void send('pick')}>Öğrenci seç<span>Rastgele seçim</span></button>
        <button onClick={() => {
          setScoreOpen((value) => !value)
          void send('score')
        }}>Takım puanı<span>Puan panelini aç</span></button>
        <button onClick={() => void send('spotlight')}>Spotlight<span>Odak işaretçisi</span></button>
        <button onClick={() => setShareOpen((value) => !value)}>Tahtaya gönder<span>Fotoğraf · PDF · Link</span></button>
      </section>

      {scoreOpen && (
        <section className="score-panel">
          <div className="score-team score-team-blue">
            <strong>Mavi Takım</strong>
            <div>
              <button type="button" onClick={() => void send('score-change', 'blue:-1')}>−1</button>
              <button type="button" onClick={() => void send('score-change', 'blue:+1')}>+1</button>
            </div>
          </div>
          <div className="score-team score-team-green">
            <strong>Yeşil Takım</strong>
            <div>
              <button type="button" onClick={() => void send('score-change', 'green:-1')}>−1</button>
              <button type="button" onClick={() => void send('score-change', 'green:+1')}>+1</button>
            </div>
          </div>
          <button type="button" className="score-reset" onClick={() => void send('score-reset')}>Puanları sıfırla</button>
        </section>
      )}

      {shareOpen && (
        <section className="share-panel">
          <div className="share-group">
            <label htmlFor="share-link">Bağlantı</label>
            <div className="share-row">
              <input
                id="share-link"
                type="url"
                placeholder="https://..."
                value={shareLink}
                onChange={(event) => setShareLink(event.target.value)}
              />
              <button type="button" onClick={() => void sendLink()}>Gönder</button>
            </div>
          </div>

          <div className="share-group">
            <label htmlFor="share-file">Fotoğraf veya PDF</label>
            <input
              id="share-file"
              type="file"
              accept="image/jpeg,image/png,application/pdf"
              onChange={(event) => setShareFile(event.target.files?.[0] ?? null)}
            />
            <small>{relayRoom
              ? 'Dosya şifreli HTTPS üzerinden kısa ömürlü transfer alanına yüklenir ve 30 dakika içinde silinir.'
              : 'Dosya yerel ağ üzerinden doğrudan tahtaya gönderilir.'}</small>
            <button type="button" className="secondary" onClick={() => void sendFile()}>Dosyayı tahtaya gönder</button>
          </div>
        </section>
      )}

      <footer>Şahin Sevin İlkokulu Akıllı Sınıf Sistemi</footer>
    </main>
  )
}

export default App

