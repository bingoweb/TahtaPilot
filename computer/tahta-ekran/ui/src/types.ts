// What the board and the window say. The board's side is board/tahtapilot-yonetim.

export type OpenWindow = { id: number; program: string; title: string }
export type Job = {
  work: 'install' | 'remove' | 'upgrade' | 'refresh'
  package: string
  state: 'starting' | 'downloading' | 'installing' | 'done' | 'failed'
  part?: number | null
  why?: string | null
  detail?: string | null
}
export type Status = {
  /** The board's own clock at this moment, in milliseconds; an older board says none. */
  at?: number | null
  /** Processor time since the start: all of it, and idle. */
  cpu: [number, number]
  heat: number | null
  /** Bytes: whole, available. */
  memory: [number, number]
  /** Bytes: whole, available, used; an older board does not say the last. */
  disk: [number, number, number?] | null
  /** Seconds since the start. */
  up: number | null
  /** Bytes since the start: received, sent. */
  net: [number, number]
  /** `unknown`: the board was too busy to say so in time. */
  desktop: { state: 'open' | 'locked' | 'out' | 'unknown'; user?: string; windows?: OpenWindow[] | null }
  job: Job | null
  /** A Windows board says so; a Pardus one says nothing. */
  os?: 'windows'
  /** The pages this board can fill; a board that says none has all of them. */
  pages?: string[]
  /** The requests it answers; a board that says none answers all of them. */
  can?: string[]
}

export type Clean = { on: boolean; at: string; days: 'all' | 'weekdays' }
type Prepare = Clean & { volume: number | null; programs: string[] }
/** `off`: switching the board off; an older board does not know it. */
export type Settings = { clean: Clean; prepare: Prepare; off?: Clean; changed?: number }
export type Cleaned = { result: string; when: string; asked: boolean; logs?: number; caches?: number; packages?: number }
export type Prepared = {
  result: string
  when: string
  asked: boolean
  closed?: number
  opened?: number
  left?: string[]
  missing?: string[]
}
export type SwitchedOff = { result: string; when: string; asked: boolean }
export type Tasks = { settings: Settings; running: string[]; clean: Cleaned | null; prepare: Prepared | null; off?: SwitchedOff | null }

/** `bare`: without a password; `since`: the day its password is from, counted from 1970. */
export type Account = { user: string; name: string; admin: boolean; locked: boolean; bare: boolean | null; since: number | null }
export type Person = Account & { here: boolean }
/** `auto`: who is logged in by itself after the start. */
export type Login = { auto: string | null; users: Account[] }

export type Device = {
  id: string
  name: string
  main: boolean
  level: number
  muted: boolean
  /** The loudspeaker in the screen. */
  screen: boolean
}
export type Picture = {
  /** Null when it is none of these. */
  mode: string | null
  /** Null when it is one in between. */
  scale: number | null
  modes: { id: string; wide: number; high: number; scales: number[] }[]
}
export type PanelPart = 'brightness' | 'contrast' | 'volume'
/** What the board cannot say is null. */
export type BoardSettings = {
  sound: { outputs: Device[] | null; microphones: Device[] | null } | null
  screen: { picture: Picture | null; text: number | null; night: { on: boolean; warmth: number } | null } | null
  panel: { brightness: number; contrast: number | null; volume: number | null } | null
  profile: { now: string | null; all: string[] } | null
}

export type Strip = { text: string; tone: 'plain' | 'busy' | 'done' | 'failed'; part: number | null; buttons: string[] }
export type Pc = {
  link: 'connecting' | 'receiving' | 'live' | 'lost'
  why: string
  /** Null while the board answers; otherwise why not, or '' at the beginning. */
  down: string | null
  strip: Strip | null
  sound: boolean
  smooth: boolean
  recording: number | 'ending' | null
  /** Files are held over the window. */
  held: boolean
  seen: boolean
  /** The board this window is for, and all of them. */
  board: BoardName
  boards: BoardName[]
  /** The id of one that is being made ready. */
  adding: string
  /** The ids of those that are being switched on. */
  waking: string[]
}

/** `wakes`: it can be called while it is off; `usb`: its network comes over a USB adapter. */
export type BoardName = { id: string; name: string; wakes?: boolean; usb?: boolean }
/** Known to the server, managed from here or not; `seen` in seconds. */
export type NewBoard = { id: string; online: boolean; version: string; seen: number | null }
export type BoardFacts = { model: string | null; serial: string | null; address: string | null }

export type Row = {
  name: string
  /** What a shortcut is called on the desktop. */
  title?: string
  folder: boolean
  size: number | null
  changed: number
  link: boolean
  /** The folder it was found in. */
  in?: string
}
export type Listing = { path: string; rows: Row[]; more: boolean; system: boolean }
export type Found = { rows: Row[]; more: boolean }
export type Places = {
  own: { kind: string; path: string }[]
  homes: { path: string; name: string; own: boolean }[]
  drives: { path: string; name: string }[]
}
/** `path` comes with files, from boards since D177. */
export type Done = { done: number; failed: { name: string; path?: string; error: string; detail: string }[] }
export type Look =
  | { kind: 'text'; text: string; cut: boolean }
  | { kind: 'picture'; type: string; data: string }
  | { kind: 'large' | 'none' }
export type Rights = { mode: number; owner: string; group: string; folder: boolean; people: { user: string; name: string }[] }
/** `path`: where the text really is, when it was opened through a link. */
export type Text = { path: string; text: string; stamp: string; system: boolean }
export type Trashed = { bin: string; id: string; name: string; from: string; when: string; folder: boolean; size: number | null }

export type Program = { id: string; name: string; file: string; package: string | null }
export type Offer = { package: string; name: string; kind: string; installed: boolean }
export type Plan = { goes: string[]; system: string | null }
export type Updates = {
  version: string
  /** `old`: null for one that comes along new. */
  waiting: { name: string; old: string | null; new: string }[]
  checked: number | null
  restart: boolean
}

/** A package file, and what installing it would do. */
export type PackageFile = {
  package: string; version: string; about: string; from: string; size: number | null
  old: string | null; older: boolean; brings: string[]; goes: string[]
}
export type Past = {
  when: string; by: string | null; failed: boolean
  did: { what: 'install' | 'upgrade' | 'downgrade' | 'again' | 'remove'; packages: { name: string; version: string }[] }[]
}
export type Source = { file: string; text: string; on: boolean; at: string; suite: string; areas: string }
/** `next` and `last` in seconds; `does`: the service it starts; `task`: it belongs to "Otomatik görevler". */
export type Timer = {
  name: string; about: string | null; start: string | null; on: boolean; kept: boolean; task: boolean
  next: number | null; last: number | null; does: string | null
}

export type Process = {
  pid: number; parent: number; name: string; command: string; user: string; state: string
  /** Ticks of the processor, until now. */
  used: number
  memory: number; nice: number; start: number
  /** The kernel's own. */
  system: boolean
}
export type Processes = { total: number; rows: Process[] }

export type Service = {
  name: string; about: string; sub: string
  active: 'active' | 'inactive' | 'failed' | 'activating' | 'deactivating' | 'reloading'
  start: string
  /** The board or the connection needs it. */
  kept: boolean
}

export type LogLine = { cursor: string; at: number | null; level: number; who: string | null; unit: string | null; text: string }
export type LogPage = { rows: LogLine[]; more: boolean; tail?: string | null }

export type Card = {
  device: string; kind: 'ethernet' | 'wifi'; state: string; uuid: string | null
  address: string[]; gateway: string | null; dns: string[]; hardware: string | null; name: string | null
}
export type Saved = {
  uuid: string; name: string; kind: 'ethernet' | 'wifi'; auto: boolean; active: boolean
  method: string; address: string; gateway: string; dns: string[]
}
export type Network = {
  devices: Card[]; saved: Saved[]; wifi: boolean
  /** Seconds until the board goes back to what it was; `ready` once the change is through. */
  trial: { left: number; ready: boolean } | null
}
/** The way to the internet, step by step; `ms` null where nothing answered. */
export type Checked = {
  gateway: { at: string; ms: number | null } | null
  names: { ok: boolean; ms: number }
  page: { ok: boolean; code: number; ms: number | null }
  servers: { host: string; ok: boolean; ms: number | null }[]
  /** Bytes in a second. */
  speed: number | null
}
export type Wireless = { name: string; signal: number; security: string; used: boolean }

export type Part = {
  path: string; size: number; kind: string | null; name: string | null; uuid: string | null; at: string | null
  used: number | null; free: number | null; room: number | null
}
export type Disk = {
  path: string; size: number; name: string | null; serial: string | null; usb: boolean
  /** Can be taken out: nothing of the board is on it. */
  loose: boolean
  /** Can only be read. */
  fixed: boolean
  parts: Part[]
  health: { well: boolean; heat: number | null; hours: number | null; worn: number | null; errors: number | null } | null
}
export type Usage = { total: number; rows: { path: string; size: number; folder: boolean }[] }

export type Opens = {
  id: string; name: string | null; about: string | null; command: string | null; on: boolean
  /** Put there for every account. */
  system: boolean
  part: boolean
}

/** `now` in seconds; `synced`: an answer came from the internet's clocks.
 *  `offset`: minutes from UTC, told by a board whose zones the browser does not know. */
export type Clock = { zone: string | null; offset?: number; auto: boolean; synced: boolean; now: number }
export type System = {
  /** The name from the next start, when it is another. */
  next?: string | null
  /** What the zones are called, in their order. */
  zoneNames?: string[]
  name: string; maker: string | null; model: string | null; serial: string | null; firmware: string | null
  system: string | null; kernel: string | null; processor: string | null; cores: number | null; graphics: string | null
  clock: Clock; zones: string[]; language: string | null; languages: string[]
  /** In use, or chosen for the next start while nobody is logged in; null when it is none of ours. */
  keyboard: string | null
}

/** Null: the board has no such setting, or nobody is logged in. Times in seconds, 0 is never. */
export type Advanced = {
  user: string | null
  screen: number | null; sleep: number | null
  button: string | null; buttons: string[]
  notices: boolean | null
  /** A stick's folder opens by itself. */
  stick: boolean | null
  /** Sticks may be used at all. */
  usb: boolean | null
  hours: { from: number; to: number; auto: boolean } | null
  /** Until when Windows waits with its updates; 0 when it does not. */
  pause?: number
}

/** One of Windows' habits; `on`: it is tamed. Null: nobody is logged in. */
type Tweak = { id: string; on: boolean | null }
/** `user`: whose own settings the switches change now. */
export type Tweaks = { user: string | null; all: Tweak[] }

export type Printer = {
  id: string; name: string | null; state: 'idle' | 'printing' | 'paused' | 'unknown'; why: string | null; main: boolean
  /** Found in the network, and found again when it is removed. */
  auto: boolean
  at: string
}
type PrintJob = { id: string; printer: string; user: string; size: number; when: string }
export type Printers = { printers: Printer[]; jobs: PrintJob[] }

/** `connected`: null when the board cannot tell. */
export type Wirelessly = { id: string; name: string; kind: string | null; paired: boolean; connected: boolean | null; battery: number | null }
/** `stopped`: its service does not run, so nothing is known. */
export type Bluetooth = { stopped: boolean; card: boolean; on: boolean; devices: Wirelessly[] }

/** One port of the board; `far`: it can be reached from the network, `open`: the firewall lets it in. */
export type Gate = { port: number; kind: 'tcp' | 'udp'; programs: string[]; far: boolean; open: boolean; needed: boolean }
/** `dropped`: packets since the rules were laid. */
export type Wall = { on: boolean; trial: boolean; dropped: number | null; rows: Gate[] }
/** What every account's browser is told; `blocked`: names of sites, `open`: no private windows. */
export type WebRules = { blocked: string[]; home: string | null; marks: { name: string; address: string }[]; open: boolean; forget: boolean; safe: boolean }
/** `kisit`: Pardus's own restrictions are on. */
export type Web = { browsers: string[]; kisit: boolean; rules: WebRules }
/** The wallpaper and the programs belong to `user`, who is logged in; the fonts to everybody. */
export type Looks = {
  user: string | null
  /** Logged in, but the desktop does not answer. */
  silent: boolean
  wallpaper: string | null
  style: string | null
  pictures: string[]
  opens: { kind: string; now: string | null; all: { id: string; name: string }[] }[] | null
  fonts: { file: string; family: string; style: string }[]
}
export type Health = {
  failed: { name: string; about: string | null }[]
  /** `most`: where the chip switches itself off; in °C. */
  heat: { chip: string | null; now: number; most: number | null }[]
  /** The last start in milliseconds; null while it goes on. */
  start: { firmware: number; loader: number; kernel: number; system: number; slow: { name: string; ms: number }[] } | null
  /** In seconds, the newest first; without an `end` the power went or it hung. */
  boots: { from: number | null; to: number | null; now: boolean; end: 'off' | 'again' | null }[]
  /** Programs that were ended in the last week because the memory was full. */
  killed: { name: string; when: number }[]
  /** An empty place has no size. */
  memory: { size: string | null; kind: string | null; speed: string | null; maker: string | null }[]
  usb: { name: string; maker: string | null }[]
}

/** One thing a scene does; the board knows only these (scenes.rs). */
export type Step =
  | { do: 'unlock' | 'close' | 'mute' | 'lock' }
  | { do: 'volume' | 'brightness'; level: number }
  | { do: 'night'; on: boolean }
  | { do: 'program'; id: string }
  | { do: 'page'; address: string }
  | { do: 'file'; path: string }
  | { do: 'message'; text: string; stays: boolean }
  | { do: 'wait'; seconds: number }
export type Scene = { name: string; steps: Step[] }
/** `step` counts from 0. */
export type Ran = { done: number; failed: { step: number; error: string; detail: string }[] }

/** What the board's journal tells of a time; everything in seconds (events.rs). */
export type Happened = {
  rows: {
    at: number
    kind: 'login' | 'logout' | 'plugged' | 'unplugged' | 'offline' | 'failed' | 'killed' | 'button' | 'remote'
    name?: string | null
    /** The network was back. */
    until?: number
    /** How a change from here ended: "tamam" or why not. */
    ended?: string
    count?: number
  }[]
  on: Health['boots']
  more: boolean
}
