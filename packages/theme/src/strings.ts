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
} as const
