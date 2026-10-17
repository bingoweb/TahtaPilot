// Every user-visible string lives here (AGENTS.md §7, docs/UX.md §4).
// Tone: short, warm, respectful; classroom language.
// School-specific words (school name, default attention text) come from the theme pack, not from here.

export const strings = {
  app: {
    name: 'TahtaPilot',
  },
  tabs: {
    live: 'Canlı',
    tools: 'Araçlar',
    bag: 'Çanta',
  },
  tools: {
    attention: 'Dikkat',
    attentionHint: 'Tahtayı odak ekranına çevir',
    timer: 'Sayaç',
    timerQuick: (minutes: number) => `${minutes} dk sayaç`,
    timerPause: 'Duraklat',
    timerResume: 'Devam',
    timerAddMinute: '+1 dk',
    timerClear: 'Kapat',
    backToLesson: 'Derse dön',
  },
  timer: {
    done: 'Süre doldu',
    paused: 'Duraklatıldı',
  },
  connection: {
    boardOnline: 'Tahta bağlı',
    boardWaiting: 'Tahta bekleniyor',
    offline: 'İnternet yok',
    shellOffline: 'Tahta şu an kapalı görünüyor. Tahtayı açıp tekrar dene.',
  },
  badge: {
    connected: (name: string) => `${name} bağlı`,
    disconnectConfirm: 'Telefon bağlantısı kesilsin mi?',
  },
  edge: {
    open: 'Araçları aç',
  },
  phase: {
    comingSoon: 'Yakında',
    demoMode: 'Demo modu: tahtaya bağlı değil',
  },
  pdfSpike: {
    menu: 'Geliştirme: PDF denemesi',
    title: 'PDF · çevrimdışı saha denemesi',
    hint: 'USB’den 20 sayfalık bir PDF seç. Ölçüm 1. sayfayı hazırladıktan sonra 19 geçişi sırayla çizer.',
    choose: 'Yerel PDF seç',
    previous: 'Önceki',
    next: 'Sonraki',
    measure: '20 sayfayı ölç',
    download: 'Raporu indir',
    close: 'Derse dön',
    canvas: 'PDF sayfası',
    empty: 'PDF bekleniyor. Dosya bu cihazda kalır.',
    working: 'Çiziliyor…',
    error: 'PDF çizilemedi. Şifresiz ve geçerli bir PDF seçerek yeniden dene.',
    reportTitle: 'TahtaPilot PDF ölçümü',
    environment: (version: string, width: number, height: number, ratio: number) => `pdf.js ${version} · çizim alanı ${width} × ${height} · piksel oranı ${ratio} · Wasm kapalı`,
    page: (page: number, total: number) => `Sayfa ${page} / ${total}`,
    summary: (count: number, max: number, p95: number) => `${count} geçiş · en uzun ${max.toFixed(1)} ms · p95 ${p95.toFixed(1)} ms`,
    target: 'Hedef: her geçiş < 300 ms. Süre, sayfa isteğinden canvas çizimi ve sonraki boyama fırsatına kadardır.',
    incomplete: '20 sayfalık ölçüm henüz tamamlanmadı.',
    underTarget: 'Bu cihazda 19 geçişin tümü hedefin altında.',
    overTarget: 'Bu cihazda hedefi aşan geçiş var.',
    fieldReminder: 'Saha kabulü: gerçek ETAP tahtası, ağ kapalı, tarih ve tahta modeli ile RESULTS.md §C’ye kaydet.',
    sample: (from: number, to: number, ms: number) => `${from} → ${to}: ${ms.toFixed(1)} ms`,
  },
} as const
