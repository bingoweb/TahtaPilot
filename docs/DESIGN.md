# Design: "Sınıf Defteri" (classroom notebook)

> Decided by the user on 2026-10-30. Binding for every screen of the phone and the board.
> This file replaces `docs/VISUAL.md` §1 ("Sakin sahne") and every colour, font, shadow and motion value written in cards before 2026-10-30. Where an older card and this file disagree, this file wins unless the card has a `**Design (2026-10-30):**` line that says otherwise. Asset mechanics (icons, `<Icon>`, `<Illustration>`, the asset test) stay in `docs/VISUAL.md`.
> Reference canvas (Claude and the user): "TahtaPilot · Tasarım keşifleri", page "Sınıf Defteri · beyaz tahta". Agents implement the values below; they do not need the canvas.

## 1. Idea

The school is a primary school (ilkokul) with **white boards**. Every element comes from an object every teacher and pupil already knows, so nothing needs explaining:

| Product moment | Classroom object |
|---|---|
| Phone surface | the teacher's squared notebook (kareli defter): squared paper and spiral holes (no margin line, user 2026-11-01) |
| Board surface | the class white board: aluminium frame, marker tray with three markers and an eraser |
| A phone's name | the name label stuck on every exercise book: "ADI … / OKULU …" |
| A new phone asks to control the board | **Yoklama** (roll call) card held on the board by a magnet |
| Sending a file | a page torn out of the notebook; on the board it slides in and magnets snap on |
| Success / error | the teacher's pen: green tick and an "ONAYLANDI" stamp, a gold star sticker; red circle and a margin note |
| Emphasis | a highlighter stroke (fosforlu kalem) behind the key words |
| Timer | marker digits rewritten every second, a wooden ruler with a marker sliding along it, a school bell at the end |

Cheerful, never childish: the teacher is the user, the class only sees the board.

## 2. Colour tokens (`packages/theme/src/tokens.css`)

Fixed for every school. A school's identity is its **logo and name** (theme pack, 1.15); theme colours are no longer applied to the interface.

| Token | Hex | Name | Use |
|---|---|---|---|
| `--tp-paper` | `#FBF8EF` | Defter | phone background |
| `--tp-paper-grid` | `#DCE6EF` | Kare çizgisi | 1 px grid every 22 px on paper; list row lines |
| `--tp-margin` | `#E79A93` | Kenar çizgisi | first ruled line on cards and the name input; **never** a margin line on the phone paper (user 2026-11-01: "kırmızı çizgi kafa karıştırıyor") |
| `--tp-board` | `#F7F8F5` | Tahta beyazı | board background |
| `--tp-frame` | `#D3D7DB` | Alüminyum | board frame, tray, handle |
| `--tp-frame-edge` | `#A9AFB5` | Alüminyum kenarı | frame inner edge, tray shadow |
| `--tp-sheet` | `#FFFFFF` | Kâğıt | sheets, cards, labels, inputs |
| `--tp-ink` | `#1E2328` | Siyah kalem | all body text and headings, phone and board |
| `--tp-ink-muted` | `#4F555C` | Kurşun kalem | secondary text (≥ 7:1 on paper and board) |
| `--tp-blue` | `#1D3F9E` | Mavi kalem | name labels, links, arrows, handwriting |
| `--tp-green` | `#1C7C45` | Yeşil kalem | approved, connected, done |
| `--tp-red` | `#C8302A` | Kırmızı kalem | errors, reject, corrections, list ticks |
| `--tp-yellow` | `#FFE14D` | Fosforlu sarı | primary button fill and highlighter. **Only ever behind `--tp-ink` text; never as text colour.** |
| `--tp-star` | `#FFC93C` | Yıldız | star sticker fill (edge `#D99A12`) |
| `--tp-wood` | `#F2C14E` | Cetvel | ruler (ticks `#6F5118`, numbers `#5A4210`) |
| `--tp-amber` | `#9A5B00` | — | "board waiting" text/indicator (≥ 4.5:1 on paper) |

Compatibility (existing code keeps working until each card restyles it): `--tp-accent: var(--tp-blue)`, `--tp-accent-ink: #FFFFFF`, `--tp-surface: var(--tp-sheet)`, `--tp-good: var(--tp-green)`, `--tp-warn: var(--tp-amber)`, `--tp-danger: var(--tp-red)`, `--tp-line: var(--tp-paper-grid)`.

Magnet colours (decoration only): `#C8302A`, `#1D3F9E`, `#1C7C45`, `#E0A21B`. Doodle colours: `#E0A21B`, `#1C7C45`, `#C8302A`.

## 3. Type

| Role | Family (npm, bundled; never a CDN) | Weights | Where |
|---|---|---|---|
| Text | Atkinson Hyperlegible Next — `@fontsource-variable/atkinson-hyperlegible-next` **5.3.0** | 400, 600, 800 | every text, every button |
| Numbers | Atkinson Hyperlegible Mono — `@fontsource-variable/atkinson-hyperlegible-mono` **5.3.0** | 700, 800 | timer digits, countdowns, times, sizes |
| Handwriting | Playpen Sans — `@fontsource-variable/playpen-sans` **5.3.0** | 600, 800 | only: values in name labels, margin notes, the phone status sentence, list numbers, the board audio card's play state (2.4v). **Never** on a button, a heading or text smaller than 18 px (phone) / 32u (board). |

All three are OFL-1.1 and include Turkish (latin-ext). Tokens: `--tp-font: 'Atkinson Hyperlegible Next Variable', 'Noto Sans', 'DejaVu Sans', sans-serif`; `--tp-font-mono: 'Atkinson Hyperlegible Mono Variable', 'DejaVu Sans Mono', monospace`; `--tp-font-hand: 'Playpen Sans Variable', var(--tp-font)`. They replace `@fontsource-variable/inter` in both apps.

## 4. Units and sizes

- **Phone:** CSS px, designed at 390 × 844, fluid width (must also work at 320). Content column has 20 px on both sides (no margin line since 2026-11-01; it used to start at 70 px). Touch targets ≥ 48 px; primary button 58 px.
- **Board:** designed at 1600 × 900. Every board length below is written as **Nu**: implement as `calc(N * var(--tp-u))` with `--tp-u: calc(100vh / 900)` on the stage root (so a 1080 p board scales by 1.2). Touch targets ≥ `--tp-touch` (64 px) **and** ≥ 64u.
- Radii: buttons 10 px (phone) / 12u (board); labels 16 px; sheets 4 px; magnets round.

## 5. Primitives (shared, `packages/scenes/src/school/`, CSS in `school.css`, prefix `tp-`)

Each is a small React component with no state. Decorative parts are `aria-hidden="true"`.

```css
.tp-paper { background-color: var(--tp-paper); background-image: linear-gradient(var(--tp-paper-grid) 1px, transparent 1px), linear-gradient(90deg, var(--tp-paper-grid) 1px, transparent 1px); background-size: 22px 22px; color: var(--tp-ink); font-family: var(--tp-font); }
.tp-paper__spiral { position: absolute; top: 10px; left: 18px; right: 18px; display: flex; justify-content: space-between; } /* 14 holes */
.tp-paper__spiral span { width: 12px; height: 12px; border-radius: 50%; background: #C9C3B4; box-shadow: inset 0 2px 0 #9C9586; }

.tp-chip { display: inline-flex; align-items: center; gap: 8px; background: var(--tp-sheet); border: 2px solid var(--tp-blue); outline: 2px solid var(--tp-sheet); box-shadow: 0 0 0 4px var(--tp-blue); border-radius: 10px; padding: 6px 12px; font-weight: 700; font-size: 13px; color: var(--tp-blue); }

.tp-name-label { position: relative; background: var(--tp-sheet); border: 3px double var(--tp-blue); border-radius: 16px; padding: 14px 18px; box-shadow: 0 2px 0 rgba(0,0,0,.08); }
.tp-name-label__row { display: grid; grid-template-columns: 78px 1fr; align-items: end; gap: 8px; padding: 6px 0; border-bottom: 1.5px dotted #9FB0D6; }
.tp-name-label__row:last-child { border-bottom: 0; }
.tp-name-label__key { font-size: 11px; font-weight: 800; letter-spacing: .1em; color: var(--tp-blue); }
.tp-name-label__value { font-family: var(--tp-font-hand); font-weight: 600; font-size: 18px; line-height: 1.2; color: var(--tp-blue); min-height: 22px; overflow-wrap: anywhere; }

.tp-btn { display: flex; align-items: center; justify-content: center; gap: 10px; min-height: 58px; width: 100%; border-radius: 10px; border: 2px solid var(--tp-ink); background: var(--tp-yellow); color: var(--tp-ink); font: 800 18px var(--tp-font); box-shadow: 3px 3px 0 var(--tp-ink); }
.tp-btn:active { transform: translate(2px, 2px); box-shadow: 1px 1px 0 var(--tp-ink); }
.tp-btn--quiet { background: var(--tp-sheet); }
.tp-btn--danger { background: var(--tp-sheet); border-color: var(--tp-red); color: #A3241F; box-shadow: none; }
.tp-btn:disabled { opacity: .5; }

.tp-tape { position: absolute; width: 90px; height: 26px; background: rgba(238,224,178,.88); }
.tp-sheet { background: var(--tp-sheet); border: 1px solid #DDE2E6; box-shadow: 0 14px 26px rgba(0,0,0,.16); }

.tp-board { background-color: var(--tp-board); color: var(--tp-ink); box-shadow: inset 0 0 0 calc(14 * var(--tp-u)) var(--tp-frame), inset 0 0 0 calc(16 * var(--tp-u)) var(--tp-frame-edge), inset 0 0 0 calc(18 * var(--tp-u)) #ECEEEF; }
.tp-board__smudge { position: absolute; border-radius: 50%; background: #8E979F; opacity: .07; filter: blur(22px); }
.tp-board__tray { position: absolute; left: calc(18 * var(--tp-u)); right: calc(18 * var(--tp-u)); bottom: calc(18 * var(--tp-u)); height: calc(30 * var(--tp-u)); background: var(--tp-frame); border-top: 3px solid #E7EAEC; box-shadow: inset 0 -4px 0 var(--tp-frame-edge), 0 -2px 6px rgba(0,0,0,.08); }
/* on the tray: three markers 96u × 16u at left 900u/1010u/1120u (caps #1E2328, #1D3F9E, #C8302A, 30u × 20u), eraser 130u × 32u at 1290u (#2F5DA8 with a #3A3F45 felt band) */

.tp-magnet { position: absolute; width: calc(34 * var(--tp-u)); height: calc(34 * var(--tp-u)); border-radius: 50%; box-shadow: inset -4px -5px 0 rgba(0,0,0,.22), 0 5px 8px rgba(0,0,0,.25); }
.tp-magnet::after { content: ""; position: absolute; left: 24%; top: 18%; width: 26%; height: 20%; border-radius: 50%; background: rgba(255,255,255,.55); }

.tp-highlight { background-image: linear-gradient(var(--tp-yellow), var(--tp-yellow)); background-repeat: no-repeat; background-position: 0 70%; background-size: 100% 42%; }

.tp-stamp { display: inline-flex; flex-direction: column; align-items: center; justify-content: center; width: 167px; height: 92px; border: 4px solid currentColor; outline: 2px solid currentColor; outline-offset: 4px; border-radius: 50%; color: var(--tp-green); transform: rotate(-8deg); }
/* content: "★ ★ ★" 11px letter-spacing .3em / text 19px 800 letter-spacing .08em / date "30.10" mono 10px */

.tp-ruler { position: relative; height: calc(96 * var(--tp-u)); background: var(--tp-wood); border-radius: 6px; box-shadow: 0 6px 0 rgba(0,0,0,.25); background-image: repeating-linear-gradient(90deg, #6F5118 0 2px, transparent 2px 27.6px); background-size: 100% calc(26 * var(--tp-u)); background-repeat: no-repeat; }
```

Other primitives (inline SVG, `aria-hidden="true"`):
- **MarkerLine** `({ d, color, width, delay })`: one `<path pathLength="1" fill="none" stroke-linecap="round" stroke-linejoin="round">` with class `tp-marker-draw`. Used for underlines, ticks, circles, arrows, pencil corner frames.
- **StarSticker**: 60 × 60 viewBox, path `M30 3 L38 21 L57 22 L42 35 L47 55 L30 44 L13 55 L18 35 L3 22 L22 21 Z`, fill `--tp-star`, stroke `#D99A12` 2.5, shine `M22 18 L26 12` stroke `#FFF3C4` 3; shown at 76 px, class `tp-sticker`.
- **Doodle** `({ kind: 'star' | 'sun' | 'wave', color })`: 60 × 60, stroke 4, `opacity: .75`, class `tp-marker-draw`; only in empty board areas of the QR screen and the content arrival note, never over content.
- **Bell**: 80 × 90, body `M40 8 C 18 8, 14 30, 14 48 L 8 64 H 72 L 66 48 C 66 30, 62 8, 40 8 Z` fill `--tp-yellow` stroke `--tp-ink` 3, clapper circle r 8, top handle 8 × 10.
- **SchoolMark** (1.15) is unchanged. **Credit is a signature since 2026-11-01** (user: the "Geliştiren" label and the big GIF "güzel görünmüyor"; the GIF is no longer shown anywhere): `strings.credit.name` "Taylan Soylu" in `--tp-font-hand` 700, `--tp-blue`, written in by a left-to-right `clip-path` reveal (1000 ms, 150 ms delay), then a red MarkerLine swash under it (delay 1050 ms) and a red nib dot that breathes (2.4 s); no visible label, `aria-label` = `credit.developer`; reduced motion shows it finished. Size = `width × 0.15` px (phone 140 → 21 px); the board sets 34u. Right-aligned wherever it appears.

## 6. Motion vocabulary (`packages/assets/animations/index.css`)

CSS only; animate `transform`, `opacity`, `clip-path`, `stroke-dashoffset`, `background-size`. One-shot unless stated. Re-trigger by re-mounting (React `key`).

| Class | Duration / easing | Meaning |
|---|---|---|
| `tp-marker-draw` | 700 ms `cubic-bezier(.4,0,.2,1)`, `--tp-delay` | a pen or marker draws a line, tick, circle or arrow |
| `tp-highlight-in` | 700 ms `cubic-bezier(.3,.7,.2,1)`, delay 200 ms | the highlighter sweeps left to right behind a word |
| `tp-tear-off` | 650 ms `cubic-bezier(.5,0,.2,1)` | a sent page leaves the notebook |
| `tp-magnet-in` | 600 ms `cubic-bezier(.2,.8,.25,1)` | a sheet slides onto the board |
| `tp-magnet-snap` | 280 ms `cubic-bezier(.3,1.8,.5,1)`, delay 500 ms | a magnet clicks on |
| `tp-stamp` | 380 ms `cubic-bezier(.2,1.4,.4,1)`, delay 650 ms | the approval stamp lands |
| `tp-sticker` | 420 ms `cubic-bezier(.2,1.5,.4,1)`, delay 900 ms | the star sticker is pressed on |
| `tp-rewrite` | 420 ms `steps(10)` | a timer digit is written again |
| `tp-bell` | 500 ms ease-in-out × 3 | the bell rings when the timer ends |
| `tp-ruler-scan` | 3 s ease-in-out, infinite alternate | **waiting only:** pairing screen A |
| `tp-circle-wait` | 3 s ease-in-out, infinite | **waiting only:** pairing screen C (replaces `tp-spin` there) |

```css
.tp-marker-draw { stroke-dasharray: 1; stroke-dashoffset: 1; animation: tp-marker-draw 700ms cubic-bezier(.4,0,.2,1) var(--tp-delay, 0ms) forwards; }
@keyframes tp-marker-draw { to { stroke-dashoffset: 0; } }
.tp-highlight-in { animation: tp-highlight-in 700ms cubic-bezier(.3,.7,.2,1) 200ms both; }
@keyframes tp-highlight-in { from { background-size: 0% 42%; } to { background-size: 100% 42%; } }
.tp-tear-off { animation: tp-tear-off 650ms cubic-bezier(.5,0,.2,1) forwards; }
@keyframes tp-tear-off { 0% { transform: rotate(0); } 18% { transform: rotate(-3deg) translateY(4px); } 100% { transform: translateY(-520px) rotate(8deg) scale(.8); opacity: 0; } }
.tp-magnet-in { animation: tp-magnet-in 600ms cubic-bezier(.2,.8,.25,1) both; }
@keyframes tp-magnet-in { 0% { transform: translateX(70px) rotate(4deg); opacity: 0; } 70% { transform: translateX(-4px) rotate(var(--tp-tilt, 0deg)); opacity: 1; } 100% { transform: rotate(var(--tp-tilt, 0deg)); opacity: 1; } }
.tp-magnet-snap { animation: tp-magnet-snap 280ms cubic-bezier(.3,1.8,.5,1) 500ms both; }
@keyframes tp-magnet-snap { from { transform: scale(0); } to { transform: scale(1); } }
.tp-stamp-in { animation: tp-stamp-in 380ms cubic-bezier(.2,1.4,.4,1) 650ms both; }
@keyframes tp-stamp-in { from { transform: scale(1.7) rotate(-8deg); opacity: 0; } to { transform: scale(1) rotate(-8deg); opacity: 1; } }
.tp-sticker { animation: tp-sticker 420ms cubic-bezier(.2,1.5,.4,1) 900ms both; }
@keyframes tp-sticker { from { transform: scale(1.5) rotate(-30deg); opacity: 0; } to { transform: scale(1) rotate(12deg); opacity: 1; } }
.tp-rewrite { animation: tp-rewrite 420ms steps(10) both; }
@keyframes tp-rewrite { from { clip-path: inset(0 100% 0 0); } to { clip-path: inset(0 0 0 0); } }
.tp-bell { transform-origin: 50% 10%; animation: tp-bell 500ms ease-in-out 3; }
@keyframes tp-bell { 0%, 100% { transform: rotate(0); } 25% { transform: rotate(14deg); } 75% { transform: rotate(-14deg); } }
.tp-ruler-scan { animation: tp-ruler-scan 3s ease-in-out infinite alternate; }
@keyframes tp-ruler-scan { from { top: 8%; } to { top: 86%; } }
.tp-circle-wait { stroke-dasharray: 1; stroke-dashoffset: 1; animation: tp-circle-wait 3s ease-in-out infinite; }
@keyframes tp-circle-wait { 0% { stroke-dashoffset: 1; opacity: 1; } 45%, 80% { stroke-dashoffset: 0; opacity: 1; } 100% { stroke-dashoffset: 0; opacity: 0; } }
```

Rules:
1. Nothing blinks (no brightness change more than 3 times per second); nothing loops except `tp-spin` (phone, connecting), `tp-laser`, `tp-ruler-scan` and `tp-circle-wait` (waiting screens only; the board's incoming-file card counts as one, 2.4v).
2. `prefers-reduced-motion: reduce`: every class above shows its **end state at once** (lines drawn, highlight full, stamp and sticker in place, sheet in place); loops stop (`tp-ruler-scan` rests at 50%, `tp-circle-wait` shows the full circle). Add these to the existing reduced-motion block.
3. Animation never carries state and nothing listens to `animationend`.

## 7. Screens

### 7.1 Phone frame (every phone screen)
`tp-paper` full screen; spiral; no margin line; top row at `top: 40px`, `left: 20px`, `right: 20px`: left a `tp-chip` (board name when known, otherwise `strings.app.name`), right `SchoolMark` 42 px. Headings 31 px / 800 / line-height 1.1 at `top: 104px`, the key words wrapped in `tp-highlight tp-highlight-in`. Body 16 px `--tp-ink-muted`. Primary button in the bottom area (`top` ≈ 660–672 px at 844 high; keep it in the bottom 40%). Credit (signature) bottom right, `width={140}`.

### 7.2 Phone pairing (1.8f)
- **A — scan (ruler, D73v):** the scanning ruler spans only the mini board (`left: 19%; right: 19%` of the 290 px picture) so it never crosses the corner brackets.
- **A — scan:** heading "Tahtadaki **kodu okut**"; body `pairing.scanHint`; a 290 × 290 illustration: four pencil corner brackets (MarkerLine, stroke `#2F3338` 5 px, delays 0/120/240/360 ms) around a mini white board (190 × 130, 6 px frame `--tp-frame`, white QR-like square), a `tp-ruler` strip 22 px high crossing it with `tp-ruler-scan`; below, three ruled rows (44 px, `--tp-paper-grid` bottom border) with red handwritten numbers in a 26 px first column (the picture is centred): `pairing.step1` "Tahtada “Telefonla bağlan”a dokun.", `pairing.step2` "Kamerayı tahtadaki koda tut.", `pairing.step3` "Açılan sayfada telefonuna ad ver."; credit.
- **B — name:** heading "Telefonuna **ad ver**"; body `pairing.nameHint` "Tahtada bu etiketle görüneceksin."; a `tp-name-label` (rotated −1.2°, tape on top) with rows `ADI` = the typed name (live; empty shows "…") and `OKULU` = `theme.schoolName`; label + input (`pairing.nameLabel`, 56 px high, 2 px ink border, radius 10, font `--tp-font-hand` 19 px blue, a blue guide line at 14 px and a red line at the bottom like a handwriting exercise book), counter `n/40` (mono 13 px); `tp-btn` `pairing.connect` "Tahtaya bağlan".
- **C — waiting:** heading "Şimdi **tahtaya bak**"; body `pairing.waitBody` "Tahtada yoklama kartın açıldı."; the words `pairing.waitAction` "“Onayla”ya dokun" (30 px 800) circled by a red MarkerLine ellipse with `tp-circle-wait`; the name label (rotated 1°); `pairing.waitHint`.
- **D — done:** a green tick (MarkerLine 160 × 130, stroke 12, `M10 70 C 30 84, 44 100, 56 118 C 80 70, 112 30, 152 8`) and next to it the `tp-stamp` "ONAYLANDI" with `tp-stamp-in`; heading `pairing.doneTitle` "Hazırsın" (40 px); `pairing.doneHint`, `pairing.homeHint`; the name label with a StarSticker at its top right (`tp-sticker`); `tp-btn` `pairing.start` "Derse başla".
- **E — error:** red banner at the top (`role="alert"`, `--tp-red` fill, white 16 px 800, warning icon) with the error's title; heading `pairing.errorTitle` "Yeni bir kod gerekiyor" (for `rate` → `pairing.rateTitle` "Biraz bekle", for network → `connection.offline`); body = the existing message; the name label at 55% opacity circled by a red MarkerLine; for `gone`/`expired` a red handwritten margin note `pairing.noteExpired` "süresi doldu!" with a small red arrow, for `rejected` `pairing.noteRejected` "reddedildi"; `tp-btn` `pairing.retry` "Yeni kodla tekrar dene" → screen A.

### 7.3 Phone app (1.11, 2.5)
- Header = the phone frame top row; the chip shows the board name and a 10 px dot: `--tp-green` online, `--tp-amber` waiting, `--tp-ink-muted` offline; the connection text sits on the chip (13 px).
- Tab bar 78 px, white, 2 px ink top border, four equal tabs since 5.6 (Tahta, Pencereler, Sistem, Çanta); active tab ink with a highlighter bar (8 px) under the label; inactive `--tp-ink-muted`.
- Buttons: primary `tp-btn`; secondary `tp-btn tp-btn--quiet`.
- Status sentence (2.5) in `--tp-font-hand` 20 px: uploading blue + a 6 px blue progress bar; opened `--tp-green` with "✓".
- **Send:** the chosen file is a white sheet with a spiral-perforated top edge (ruled every 24 px), a type badge (PDF red / image blue / video green / audio amber, white 13 px mono 800); on send `tp-tear-off` and the perforated stub stays; "Bugün gönderilenler" (2.5 Bag list) as ruled rows with a red hand-drawn tick, name and time.
- **Send as built (2.5v, 2026-11-01):** the secondary actions are tiles (icon over label, 76 px, 15 px) so two of them never wrap mid-word at 320 px; a single secondary action is a full-width 48 px row. Status sentence `--tp-font-hand` 700 20 px, blue; opened `--tp-green`; failed `--tp-red`; the hint under it 15 px `--tp-ink-muted`. The data question shows the chosen file as a white sheet (`.k-send-sheet`: spiral holes on top, rules every 24 px, rotated −0.6°) with the type badge (`.k-badge--pdf|image|video|audio`, extension in Latin upper case — never `tr-TR`, "GIF" not "GİF") and the name in blue handwriting; it enters with `k-sheet-in` (260 ms, off under reduced motion). Bag: heading `bag.title` "Bu derste gönderilenler" (hand 22 px), rows 64 px with a red MarkerLine tick, the name (16 px 700, two lines at most), the badge and a compact "Tekrar aç" (width auto, 15 px); the newest row slides in with `k-sheet-in`. The "Web adresi gönder" button is not shown until 2.7 ships (user 2026-11-01).
- **Batch, retry and paste as built (2.9v, 2026-11-03):** a secondary action left alone after the tile pairs ("Kopyaladığını gönder") is a full-width 48 px row. `PasteSheet` = the torn-out sheet with the title (800 15 px) over a ruled writing area (min 120 px, 2 px dashed `--tp-blue` border, rules every 24 px) whose empty state shows `send.pasteHint` "Parmağını buraya basılı tut, “Yapıştır”a dokun." in blue handwriting 18 px at 70 %; no instruction about settings. Several shared files: the first file's sheet lies on a two-sheet stack (offset 5/6 and 10/12 px) and `share.moreFiles` is a blue handwritten note (18 px). Batch navigator: two square 48 px buttons at the ends, the position `{i}/{n}` centred in blue handwriting 22 px. "Tekrar dene" sits 8 px under the red error line, 17 px. No new motion.
- Feedback (1.11 §5): `ack.ok` → a red tick MarkerLine on the button for 900 ms; error → red line at the bottom for 4 s.
- **Timer on the phone (D73v, 2026-11-01):** the ring under the board preview is a progress ring; its time uses the same `formatClock` (`m:ss`) as the board, never a zero-padded minute. Timer tiles in Tools: `tools.timerQuick(m)` with the hint `tools.timerHint` "Tahtada geri sayım" (not the repeated word "Sayaç").

- **Remote for model-2 boards as built ([C] 5.6, 2026-12-16):** the model-1 preview, timer ring and Tools tab are gone. **Tahta:** the board's real screen (`.k-screen`, 16:9, 7 px `--tp-frame` border with a 12 px bottom edge, ink glass, `object-fit: contain`); a tap asks for one frame, "Canlı izle" for 60 s of frames (red frame and a mono "Canlı · N sn" count, "Durdur"); under it "Son görüntü hh:mm:ss" in 13 px mono. Then the remote for the front program: "Önde: <tür>" in blue handwriting 20 px with the program name (14 px muted); two equal 72 px keys, previous quiet and next yellow (media: a play/pause primary and a 6 px blue position bar with `m:ss / m:ss` mono); a row of 68 px ink-bordered tiles with only the keys the agent maps for that kind (fullscreen pressed = ink fill with a yellow shadow, "Sunumu başlat" for slides); "Programı kapat" as a red underlined text link that opens a confirm sheet. **Confirm sheet** (`.k-confirm`): the torn-out sheet with a 4 px red left edge, question 18 px 800, the danger yes and a quiet "Vazgeç" (focused). **Pencereler:** ruled 64 px rows, newest first: kind icon, program name 16 px 800 (front one highlighted, "önde"), kind and "küçültüldü" 13 px muted; "Küçült" and a red × (with confirm) as 48 px square keys; "Masaüstünü göster" quiet button; "Program aç" groups (Ders araçları, Ofis, İnternet, Pardus) as 56 px ink-bordered tiles in an auto-fill grid (min 136 px). **Sistem:** volume as a 32 px mono number between two 64 px square keys plus a range slider that sends on release and the mute switch (the D79 switch); "Ekranı kilitle"; power off and restart as danger buttons behind the confirm sheet, disabled with a hint when the board does not allow them; while a countdown runs, a red-bordered card "Tahta N saniye sonra kapanacak" with a yellow "İptal et", repeated sticky at the top of every other tab; "Denetimi bırak" with its hint; install hint and Credit at the end. **Pairing code:** four 64 × 72 px boxes (56 px under 340 px) with 34 px mono blue digits over a hidden numeric `one-time-code` field; a wrong code turns the boxes red and writes the left tries as the red handwritten note with an arrow.

### 7.4 Board frame (every stage view that covers the screen)
`tp-board` full screen, two `tp-board__smudge`s and one faint grey scribble (old writing, 7% opacity), the tray with markers and eraser at the bottom. Handle (28 × 120 since 2026-11-12, was 48 × 160 in 1.12): slim aluminium tab, `--tp-frame` with a 2px `--tp-frame-edge` border, radius 10px on the left, three dark grooves 12 × 4 px (gap 10px); opacity .6 at rest, 1 while pressed or while a phone is linked (150 ms). Hidden while another app is full screen and for 15 min after "Tutamacı 15 dakika gizle" (ADR 0016). Close buttons: 72u round, white, 3u ink border, ink ×.

### 7.5 Board QR (1.7c)
Left column at 120u/110u, width 660u: `pairing.qrKicker` "Sınıf tahtası" (30u, 600, muted); title "Telefonla **bağlan**" (92u, 800, highlight on the second word, delay 800 ms); hint `pairing.qrHint` (38u); a countdown row `pairing.qrNext` "Yeni kod" (26u muted) + `m:ss` until the next refresh (60u mono 800). A blue hand-drawn arrow (MarkerLine 6u, delay 1.1 s) from the text to the code. The code: a white sheet (440u × 480u, `tp-sheet`, rotated −2°, `tp-magnet-in`) with a red and a blue magnet on its top edge (`tp-magnet-snap`, second +100 ms), the QR at 340u and under it `pairing.qrCaption` "Telefonla okut" (22u 800). Bottom left `SchoolMark` 84u + school name (26u 800); bottom right Credit signature 34u. Doodles: star (820u, 110u), sun (120u, 640u), wave (720u, 640u). Close button at top right, always (D93, user 2026-11-02): closing the automatic view keeps it closed until the shell restarts; "Telefonla bağlan" in the handle menu opens it again.

### 7.6 Board Yoklama (1.8e)
Heading `approval.heading` "Yoklama" (64u 800) at 140u/70u with a red MarkerLine underline. A ruled index card (1120u × 580u at 240u/200u, white, ruled every 56u from 150u, red line at 120u, `tp-sheet`, rotated 0.6°, `tp-magnet-in`) held by a green magnet at the top centre. Inside (padding 44u 64u): `approval.kicker` "YENİ TELEFON" (22u 800, letter-spacing .14em, `#A3241F`); the phone name (80u 800, one line, ellipsis); `approval.hint` "Bu telefon tahtayı yönetmek istiyor. Senin telefonunsa onayla." (32u muted); at the bottom a grid `1.6fr 1fr`, gap 30u: `approval.accept` "Onayla" — 132u high, yellow, 3u ink border, `6u 6u 0` ink shadow, 46u 800, an ink tick icon; `approval.reject` "Reddet" — `tp-btn--danger` look, 132u, 40u 800, red ×. No countdown.

### 7.7 Board timer scene (1.12)
Title "Sayaç" (54u 800) at 120u/60u. Digits `mm:ss` centred at 130u: four digit boxes 220u wide, mono 800 300u, `--tp-ink`; a digit that changes re-mounts with `tp-rewrite`; the last 10 s all digits `--tp-red`. Under them a `tp-ruler` (left 140u, right 230u, at 560u) numbered 1–4 (minutes for a 5-minute timer; generally the duration split into 5 equal parts) with a blue marker (26u × 84u, white body, blue cap 26u, rotated 14°) whose `left` = elapsed fraction, `transition: left 1s linear`. The Bell at 1410u/560u gets `tp-bell` once when the time reaches 0. In the phone preview the same layout scaled down.

### 7.8 Board content arrival (2.4)
The page or image sheet enters with `tp-magnet-in` (sheet white, `tp-sheet`, two magnets at the top corners with `tp-magnet-snap`). A note at the top right for 4 s: `content.arrived` "Tahtaya geldi" (40u 800, highlighted) and below it `content.arrivedFrom(name)` → `` `${name} gönderdi` `` (24u; only when the controller name is known) — the file name is never shown (2.4 Don't). Two small doodle stars beside it.

**As built ([C] 2.4v, 2026-11-06, Kalem method, painted art by user decision; shipped after 7 Kalem audit rounds at 3,18/5 — not yet passing, polish continues in [C] 2.4w):** painted pictures in `apps/sahne/src/sanat/` (WebP, metadata and C2PA stripped): `tahta.webp` (white board with aluminium frame, 9-slice `border-image` slice 30, width 20u), `tepsi.webp` (marker tray 440u × 52u, bottom right), `miknatis-{kirmizi,mavi,yesil,sari}.webp` (matte magnets 40u; 32u on a photo or video), `kagit.webp` (torn paper: only the arrival note), `yapiskan.webp` (sticky note: the timer, no magnet), `serit.webp` (torn strip: page label and incoming card), `hata-fisi.webp` (red-bordered correction slip: every failure), `kart.webp` (ruled index card: audio), `yildiz-{buyuk,kucuk}.webp` (matte gold stickers), `ikon-{ses,uyari,kagit}.webp` (marker-drawn icons). Each object has its own paper. Layout (u): content box PDF `top 46, bottom 96` with a 6u white mat; photo/video `top 166, bottom 96` with the arrival note as a one-line strip in the free band above and a white print border (24u photo, 22u video) carrying the magnets; close button always at the same spot (50u from the top); play/pause bottom right for audio and video; page label `content.pageOf` on the strip bottom left, fades in 420 ms after the page. Motion: sheet `tp-magnet-in`, magnets land at 220/290 ms with a 3u settle of the sheet (`s-settle`), arrival note in at 380 ms (highlighter 600 ms), lifts off at 3.7–4 s; page turn 460 ms `cubic-bezier(.45,.05,.25,1)` from the side it was turned to; incoming card drops in (360 ms) with its magnet 200 ms later and a looping blue pen circle (waiting state); failure slip tilted −3°. Type scale 26/34/44/88u. Strings `content.play` "Oynat", `content.pause` "Duraklat", `content.failedOnBoard` "Dosya açılamadı. Telefondan yeniden gönder.". Audio state (`content.playing`/`content.paused`) in blue handwriting 44u is an allowed handwriting use (§3 amended 2026-11-06).

### 7.9 Board attention scene (1.12)
White board; the theme's attention message centred, 800, ≥ 8% of the height, highlighted with `tp-highlight-in`; a red MarkerLine underline below it.

### 7.10 Cosmetic audit decisions (2026-11-01, user choices marked)
- **Live tab (user):** the sent file is shown as a notebook sheet (`k-sending`) that tears off toward the board preview when it opens; when nothing is being sent, "Son gönderilenler" shows the three newest Bag items as small sheets that reopen with one touch (D78). File names are shown without their extension everywhere; the badge carries the type.
- **Tools tab (user):** "Dikkat" is a switch whose on state is visible (green track, the theme message in the hint); the timer is one row of four equal minute buttons, with the running timer's `m:ss` and its controls under it (D79).
- **Board QR (user):** no "Yeni kod" countdown; a 4u blue pen line under the code shrinks to zero until the code refreshes (D80).
- **Pairing name (user):** example text "Örnek: Ayşe Öğretmen" and two chips "Öğretmen telefonu", "Ders telefonu" (D81).
- **Claude:** Yoklama name wraps to two lines (64u above 18 characters); attention message 190u; timer digits in `--tp-font` 800 tabular (no slashed zero); QR hint balanced; "Telefonları unut" last and in the danger look; pairing A body shortened; pairing E (expired) without the repeated red banner (D82v).

### 7.11 Lab page (developer only, [C] 1.35v, 2026-11-06)
Not the teacher's notebook: a technician's service bench (shipped after 7 Kalem rounds at 2,4–2,7/5; polish continues). Painted pictures in `apps/kumanda/src/lab/sanat/`: `tezgah.webp` (dark slate cutting mat, mirrored 1024 px tile), `etiket.webp` (cream service tag with eyelet, 9-slice: board list and the key screen), `atas.webp` (blue paper clip on the eyelet strip of the selected board), `polaroid.webp` (instant-photo frame, 9-slice, round the screenshot; time on the wide bottom border), `bant-1/2.webp` (masking tape), `fis.webp` (thermal receipt, one stretched sheet: command result and board state, titled `lab.outputTitle`, `lab.stateTitle`), `kagit.webp` (offline note, result stamp). Layout: tags | photo + result | keys + state. Keys 48 px, lighter face #4A535B, dashed when disabled; type 14/16/20/24 px (16 px minimum at 390 px); self-test as a rotated stamp; live view = red outline on the photo and a steady "CANLI" lamp; motion: photo drops and develops (700 ms), tape presses on (+60 ms), result prints (520 ms), stamp lands after printing; never yellow text. Checked at 1440 × 900 and 390 px.

## 8. Checklist for every visual card
- **Kalem method (user 2026-11-06):** plan each motion moment and its drawing engine (CSS, inline SVG or plain canvas; D10 unchanged), capture 12-frame strips of every moment and pass Kalem's 14-axis audit by a fresh auditor before a look card counts as done. Painted pictures are generated in ChatGPT, keyed from magenta, stripped of metadata and C2PA.
- Values from this file or the card; no new colour, font, shadow, radius or motion.
- Yellow never as text; text on yellow is always `--tp-ink`.
- Handwriting only where §3 allows.
- Reduced motion shows end states.
- 320 px phone width: no horizontal overflow; long names wrap inside labels and ellipsis in chips/cards.
- Turkish copied character for character from the card.
