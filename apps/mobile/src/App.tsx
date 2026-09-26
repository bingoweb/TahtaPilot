import { useMemo, useState } from 'react'
import { HubConnectionBuilder, HubConnectionState } from '@microsoft/signalr'
import './App.css'

const gatewayUrl = import.meta.env.VITE_GATEWAY_URL ?? 'http://localhost:7147'

type SessionInfo = {
  sessionId: string
  pairingCode: string
  schoolName: string
  boardName: string
  expiresAtUtc: string
}

function App() {
  const [session, setSession] = useState<SessionInfo | null>(null)
  const [status, setStatus] = useState('Tahtaya bağlanmaya hazır')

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
    const response = await fetch(`${gatewayUrl}/api/session`)
    if (!response.ok) throw new Error('Oturum alınamadı')

    const info = (await response.json()) as SessionInfo
    setSession(info)

    if (connection.state === HubConnectionState.Disconnected) {
      await connection.start()
    }
    await connection.invoke('JoinSession', info.sessionId)
    setStatus(`${info.boardName} bağlı`)
  }

  const send = async (type: string, payload?: string) => {
    if (!session || connection.state !== HubConnectionState.Connected) {
      setStatus('Önce tahtaya bağlan')
      return
    }

    await connection.invoke('SendCommand', session.sessionId, { type, payload })
    setStatus('Komut gönderildi ✓')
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
          {session && <span>{session.pairingCode} · {session.boardName}</span>}
        </div>
        <button className="primary" type="button" onClick={() => void connect()}>
          {session ? 'Yeniden bağlan' : 'Tahtaya bağlan'}
        </button>
      </section>

      <section className="grid">
        <button onClick={() => void send('attention', 'Bana bakın')}>Dikkat modu<span>Bana bakın ekranı</span></button>
        <button onClick={() => void send('timer', '05:00')}>5 dk sayaç<span>Hızlı başlat</span></button>
        <button onClick={() => void send('pick')}>Öğrenci seç<span>Rastgele seçim</span></button>
        <button onClick={() => void send('score')}>Takım puanı<span>Puan panelini aç</span></button>
        <button onClick={() => void send('spotlight')}>Spotlight<span>Odak işaretçisi</span></button>
        <button onClick={() => void send('share')}>Tahtaya gönder<span>Fotoğraf · PDF · Link</span></button>
      </section>

      <footer>Şahin Sevin İlkokulu Akıllı Sınıf Sistemi</footer>
    </main>
  )
}

export default App

