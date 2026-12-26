# Design: formal and institutional

> Decided on 2026-12-16 (ADR 0022: the user asked for a formal, corporate look for teachers, without metaphors or concepts). Binding for the phone, the lab page and everything the board shows of TahtaPilot. It replaces "Gece uçuşu" (ADR 0021) and every colour, font and motion value written in cards before that date. Asset mechanics (`<Icon>`, the asset test) stay in `docs/VISUAL.md`.

## 1. Principles

TahtaPilot looks like a school's official software: calm, orderly, trustworthy. A navy title band with a thin red rule, a light page, white panels with plain titles (grey title strips on the computer), tables and plain lists. No scenes, no metaphors, no decorative motion, no playful type. The teacher is addressed formally with "siz".

## 2. Colour tokens (`packages/theme/src/tokens.css`)

Fixed for every school. A school's identity is its logo and name (theme pack).

| Token | Hex | Use |
|---|---|---|
| `--tp-page` | `#DDE4EC` | page background |
| `--tp-panel` | `#FFFFFF` | panels, fields, list rows |
| `--tp-panel-head` | `#F2F5F8` | panel title strips, hover, quiet areas |
| `--tp-line` | `#C9D3DD` | hairlines, panel borders |
| `--tp-line-strong` | `#8A98A7` | field borders, dashed empty areas |
| `--tp-ink` | `#15212C` | text |
| `--tp-ink-muted` | `#46525F` | secondary text, labels |
| `--tp-navy` | `#143F6B` | primary action, active tab, links, focus ring |
| `--tp-navy-dark` | `#0E2E50` | title band, dock's active state, QR modules |
| `--tp-navy-soft` | `#E6EDF5` | selected row, hover on navy outlines |
| `--tp-on-navy`, `--tp-on-navy-muted` | `#FFFFFF`, `#C9D6E4` | text on the navy band |
| `--tp-red`, `--tp-red-soft` | `#A3302E`, `#F8E9E8` | the band's rule, errors, destructive actions, live |
| `--tp-green`, `--tp-green-soft` | `#11653F`, `#E3F1EA` | connected, done, approved |
| `--tp-amber`, `--tp-amber-soft` | `#835400`, `#FBF1DC` | warnings, offline |

Contrast is tested (`contrast.test.ts`): ink and ink-muted on page, panel and panel-head; navy, red, green and amber text on panel and on their own soft fill; white on navy, navy-dark, red and green, all at least 4.5.

## 3. Type

- `--tp-font`: IBM Plex Sans Variable (bundled, weight axis 100–700).
- Page title 20–22 px / 600; panel titles on the phone 16 px / 600, navy-dark; title strips elsewhere 13 px / 600, uppercase, letter spacing 0.05 em, navy-dark; body 15–16 px / 400, line height 1.45; buttons 15–16 px / 600.
- `--tp-font-hand`: Playpen Sans for the developer's signature only.
- Numbers that change (time, volume, progress, codes): `tabular-nums`.

## 4. Sizes

- Touch targets at least 48 px (`--tp-touch-phone`); main buttons 50 px.
- Radii: `--tp-radius` 6 px (panels, sheets), `--tp-radius-small` 4 px (buttons, fields, chips).
- Phone column at most 520 px; supports 320 px width; safe-area insets on every edge.
- Shadows only `--tp-shadow` (one soft line under panels) and a stronger one for dialogs.

## 5. Components (phone, `apps/kumanda/src/app.css`, prefix `k-`)

- **Three places, one button:** the phone has Tahta, Programlar and Ayarlar, and "Gönder" in reach from each. What a lesson needs all the time (picture, keys, volume) is on Tahta and fits 390×664 without scrolling; what is rare goes behind "Diğer" or to Ayarlar.
- **Title band** (`k-top`): navy-dark, 3 px red bottom rule; the school mark, the board's name and under it the connection (`k-status`: a full dot when the board answers, a ring when not, always with the word).
- **Panels** (`k-card`, `k-pad`, `k-screen`, `k-volume`): white, 1 px line, a plain title (`.k-title`); a list line that does one thing is a `k-row`.
- **Screen** (`k-screen`): the board's picture, as tall as the keys under it allow; below it "Yenile" with the picture's time and "Canlı izle"; live adds a red edge and a red dot.
- **Pad** (`k-pad`): the program in front with "Kapat", previous/next as two large buttons (next is navy and wider) or play for media, then one row of view keys; "Diğer" opens the rare ones. With no program it offers "Tahtaya gönder" and "Program aç".
- **Volume** (`k-volume`): mute, the level, minus and plus; taps in a row become one intent and the chosen level shows at once.
- **Dock** (`k-dock`): a white full-width bar with the three tabs and the wide navy "Gönder" (`k-fab`); the active tab is navy with a top rule.
- **Sheets** (`Sheet`, `k-sheet`): a native `<dialog>` with a navy title strip; close, Escape, Android's back gesture and a tap outside all close it, and the focus stays inside. A sheet that asks something (`question`) ignores a tap outside and has "Vazgeç". The send sheet has one large tile "Dosya seç", three small ones and the last three files.
- **Messages** stick above the dock (`k-send__float`) and keep their own room at the page's end, so they never cover the last keys for good. The sending card (`k-send__card`) is one card: file, state and a progress line.
- **Away** (`AwayScreen`): when the board cannot be managed, one card says why in place of the keys; standby has "Yeniden bağlan".
- **States** (`StateMark`): an icon in a bordered square with a title and one sentence.
- **Pairing**: a three-step indicator (`k-steps`), numbered instructions, a summary table on the last screen only (`k-summary`: phone name, school, state, date) and four code cells (`k-code`); a wrong code outlines them red.
- **Buttons**: `tp-btn` navy fill; `--quiet` white with a navy outline; `--danger` red outline. Disabled buttons are grey.

## 6. Motion

Short and functional, no library: the Web Animations API in `apps/kumanda/src/motion.ts` and CSS.

| Moment | Where | Value |
|---|---|---|
| Press | `tp-press` | scale 0.98, 120 ms |
| Screen change | `useReveal` | `[data-reveal]` items fade from 6 px below, 180 ms |
| Send sheet | `openSheet` | slides up, 220 ms |
| Sent | `confirmOnScreen` | a green ring on the screen panel fades out, 900 ms |
| New screenshot | `fadeIn` | opacity 0.4 to 1, 200 ms |
| Waiting | CSS | spinner, a moving line on the sending card, the live dot (1.6 s, opacity only) |

Rules: no flashing faster than three times a second; loops only where something waits or is live; "reduce motion" turns every moment and loop off; motion never changes state and no intent waits for an animation.

## 7. Board

- **Pairing window** (ADR 0052, `board/tahtapilot-masaustu/assets/*.html` → `.png`, drawn by `pairing_window.rs`): the poster `baglan-afis` (1600 × 900: navy band with a red rule, "Telefonu tahtaya bağlayın", three numbered steps in a white list, the white QR card at x 920, y 150, side 600, "Karekod 3 dakika açık kalır."), `baglan-bekle` (500 × 500, in the card while the invite is on its way), `baglan-kod` (1600 × 900, four white boxes for the digits and an outlined red “Reddet”) and `rakamlar` (the digits, 220 × 300 each). The QR modules are navy-dark (`poster.rs`). Changing one: edit its HTML, render it with headless Chrome at its size, keep the places or update the constants in `poster.rs`; the tests check the card is white, the code lands in it and the digits fill their boxes.
- **Menu icons** (`board/tahtapilot-masaustu/menu/icons`): 64 px navy squares with a white phone outline and a white round badge: a QR and a green tick (connect), a red square (end control), a red cross (forget phones).
- **Notifications**: plain sentences in the "siz" form.

## 8. Lab page (`apps/kumanda/src/lab/lab.css`, prefix `lab-`)

An administration panel with the same tokens and font: the board list is a panel under a navy title band; the selected board has a navy left rule on navy-soft; online is a green dot. The screenshot and the commands are white panels; the first key (screenshot) is navy; live turns red. Results are panels with grey title strips; monospace only for ids, versions and JSON.

## 9. Management screen on the computer (`computer/tahta-ekran/ui`, prefix `y-`, ADR 0025)

An administration panel in the product's own formal look (ADR 0039; the owner, 2026-12-20: "gerçek, profesyonel ve çok kurumsal bir şirketin uygulaması gibi olmalı"). §1–§4 hold here too. `ui/src/office.css` adds only what a wide screen needs, and `src/paint.rs` draws what lies over the live screen in the same colours.

- **Elegance** (the owner, the same day: "kurumsal ama çok daha şık olmalı"): depth comes from soft navy-tinted shadows and room, not from lines and strips. The page is a light ground with no band over it; one panel alone is deep navy, the board's state.
- **Instrument** (the owner, the same day: "dijital ekran gibi olan yerlerde gerçek dijital yazı ... çok gelişmiş bir panel havası", bold but not overdone): what the board measures is read as on an instrument. A glass (`y-glass`, near-black navy, inset) holds numbers in seven segments (`Lcd`, DSEG7 Classic; the unlit segments show faintly behind, width fixed by `digits`), levels in rows of twenty lamps (`Lamps`, also the meters on white panels) and the processor's last three minutes on a field of 60 × 8 lamps. A level that is set and a time of day stand in a small glass (`Readout`); the foot of every page is one such strip. Segments are for numbers only: names, units and every sentence stay in Hanken Grotesk, and screen readers get the plain number. A warm tone marks what is near its limit.
- **Machine** (the owner, the same day: "bir program değil de bir makina gibi görünsün": a cockpit, a mixing desk, a dashboard): `machine.css`, loaded after `app.css`, re-skins the screen as a control panel; the layout stays. A graphite chassis with brushed hairlines (`#14181D`), module plates (`#20262D`) whose names are engraved small capitals behind a lit mark. What a hand touches is raised, what is read is inset: keys with a top light and a dark foot that travel 2 px when pressed, the main key lit blue, the five quick keys each with a ready lamp; wells for fields, the search and the chosen page; a rocker switch whose slot glows green when on; a fader with a marked groove and a metal cap; tags as a lamp with its word; section keys with an amber lamp for the one in view. The school's logo keeps its white: an enamel nameplate held by two screws. Light text `#E9EEF3` on the plates is 11.9:1; lit blue `#8CC8FF` 7.8:1 (measured). The values of §1–§4 for the light look do not apply to this screen; the live screen's native bar (`src/paint.rs`) carries the same graphite.
- **A real panel** (how the scene is built still holds; its light, materials, type and measured contrast are replaced by **Devices** below) (the owner, the same day: "tam gerçekçi bir dashboard", "tüm detaylar internetten gerçek modeller indirerek", "eski mersedeslerde olduğu gibi ahşap ve deri ... tamamen gerçek dokular", "gerçek hareket eden düğmeler", "windows un uygulamaya koyduğu çerçeveyi de kaldır", and after pictures cut in nine looked pasted on: "her şey gerçek olmalı, radikal düşün"): the panel is a scene lit while the program runs (`ui/src/panel/sahne.ts`, WebGL 2, no library). `parcalar.ts` reads where the page lays out each part and gives it a height and a material: the body brown leather, the rack black leather behind a chrome strip, plates of lacquered walnut screwed at the corners, keys of black bakelite, wells and glass sunk, faders and rockers with metal caps, lamps as lenses in chrome rings, the nameplate ivory enamel in a chrome frame. The materials are scans (ambientCG and Poly Haven, CC0; `computer/tahta-ekran/panel/`), tiled at their true size, so grain never stretches and each plate is cut from another part of the sheet. A second pass lights the relief: a window at the upper left, the shadow each part throws, less light in corners, lacquer that mirrors the window. A pressed key really goes down and its shadow shortens; a rocker's cap slides; a fader's cap follows the hand. The page keeps words, digits and icons on top, so every legend sits exactly in its part. Lettering is a panel's too, and its three kinds never look alike (the owner refused brass plates, "sarı renk hiç olmadı sırıttı", and black plates under every word, "başlık, yazı, düğme hep birbirine karıştı"): the face is Barlow at 16 px, weight 500, after the print on gauges and switchboards (he chose it over the narrower cut: "doğru yönde ama fazla dar ve küçük"); a module's name is cut into the wood in spaced capitals over an inlaid metal line; the name of a control is a small legend in spaced capitals; what a row says is plain print on the wood with one very soft shadow and nothing behind it; a note is in italics; what is only read (an address, a duration) stands lit in a fixed-width face on a black plate let into the wood; only a key is dark and stands up. What lies above the scene (a dialog, a menu) is of the same walnut. Colours of words follow: ivory, amber for what is lit (`panel.css`); measured on the lit scene at 1440×900 against the brightest quarter of each surface: body words 7.2:1 on leather and 7.4:1 on the lacquer's glare, muted words 5.2:1 and 5.3:1, amber 5.0:1 and 5.1:1. Without WebGL 2 the drawn machine of `machine.css` stays. The window has no frame of the system's: three keys at the top right (small, large, close), the top rail and the nameplate drag it, a double click enlarges it, every edge sizes it. Beside the live screen, where the page is only the rack, the same three keys are on the toolbar and its bare part drags the window.
- **Devices, lit as a photograph (5.71)** (the owner, 2026-12-20: "parlak değil daha mat ve profesyonelce", "arkaplanın tamamen gerçek siyah deri olmasını istiyorum", "ışıkları da gövdeye göre renklendir ... renkleri kutunun anlamına göre dağıt"; 2026-12-23: "arayüzünü ... gerçekçileştir, mükemmelleştir"): the panel is one scene, and since 5.71 everything a hand touches is part of it; no picture of a key or a lamp is pasted on. `parcalar.ts` says what stands where, how high and of what; `isik.ts` lights it.
  - **Light:** one large soft window at the upper left, a dim fill from the right, and the lamps, which light what stands round them. At rest 28 exposures are added up, each from another point of the window and another place inside the pixel, so shadows are soft and edges smooth; only what changed is lit again: each part with 28 px round it for its shadow, parts that stand closer together as one, never the whole space between two distant ones. A change is first shown with 4 to 28 exposures of the same light and takes the rest unseen, so nothing flashes under the pointer.
  - **Sheets** (`sahne.ts`): the window, each 640 px of a page and every dialog or menu has a plain canvas under its words. Never show the WebGL canvas itself: Windows then draws all letters above it without ClearType, and they change whenever a key moves.
  - **Materials** are scans at their true size (`panel/README.md`): black leather for the ground, the padded rack with its sewn edge and the roll at the foot; brushed metal for the graphite and silver cases, rims and knobs; moulded plastic for keys and the painted cases. The hide gives way round every case, a case has a bare milled edge and socket-head screws.
  - **Bodies** say what a device is for, each with one light of its own (`BODIES` in `govde.ts`, `[data-body]` in `panel.css`): measuring and facts silver with blue, sound and picture olive with green, the network navy with ice blue, timed work cream with orange, security and power oxblood with red (its lit runs and on lamps green), the rest graphite. Only graphite and silver are bare metal, the others are painted. Lamps that warn keep green, amber and red. Dialogs and menus are painted graphite, each with a scene of its own, also when a question lies over a dialog.
  - **Keys** are caps in a slot: hollowed for the finger, 8 px corners, a little higher under the pointer, down while pressed; the rack's key of the page in view stays half down with its amber lamp lit. The main key is steel blue with white words. Keys with a sign alone are round. An unlit key lies low in its slot, darker, without a light.
  - **Dials** (`Gauge`): a turned rim, a deep face, a needle that comes from under the hub, so it never crosses a digit; it is drawn by the page (`Gauge`), not by the scene, so that a new reading does not wake the scene; under 116 px the name stands below the dial; 31 ticks over 270°, amber from 85 %, red from 95 %, the sentence beside it. **Faders** have a knurled knob over a scored scale, **switches** a turned cap in a slot lit on its free side.
  - **Curves:** cases 16 px, switches and one-line slots round-ended, time windows too. **Lit legends:** a case's name stands in a small black window in the case's own light. The nameplate is a black field in a brushed rim with the logo in one light tone. Nothing shines: no lacquer, no chrome.
- **What floats (5.51):** a dialog's name is a lit legend in a dark slot, as on a case; a long question takes a second line in the same slot. The row that is meant in the search, a menu and an open list is a round dark slot with lit words; the page draws it, because it moves with the pointer and an open list stands outside the scene. The ground behind is darkened, never blurred. A message is a narrow case at the foot with a lamp at its left (green done, amber running, red failed) beside the sign and the words; how far a job is runs along its lower edge. `panel/bak.mjs pencere` opens and measures them all.
- **Names and values (5.52):** facts (`.y-facts`) on a plate with more than 680 px inside stand in two columns, each value right after its name, with a scored line between rows; a long value wraps in its column. In lists of saved things (`.y-saved`: printers, connections) what a thing is now stands as a tag beside its name, and what can be done with it at the right, on a line of its own there when both do not fit.
- **One size for one kind (5.53):** a key, a list, a round key and a field are 38 px high wherever they stand, in a plate's head too; a tag is 26 px; two plates stand 20 px apart. The rail scrolls by itself so that the page that is shown is always in sight. Words on the bare hide (page notes, names of a row of keys) are #E2E7EC, because the hide is lit brightest at the top of a wide window.
- **The wheel** (`kaydir.ts`): the browser scrolls a page ahead of the program, so words would run off their keys. So a page (`.y-body`) carries its own ground inside what scrolls, lit one view ahead, and the browser moves both together. Lists, the rack and dialogs are turned by the program, in the very frame the scene is lit for. A new part that scrolls needs `overflow: auto` and its class in `SCROLLS` (`parcalar.ts`).
- **New boards (5.63, D149):** in the boards dialog, the available model, serial and address share one wrapping line under the state, joined with " · ". The title and foot stay visible while the middle scrolls; each list keeps its own height limit. Online boards offer an "Ekranda göster" key, whose result names the board's first eight digits; the list puts online boards and the most recently seen first. A board that did not answer is asked again on the next search, while one that answered is kept.
- **The list of boards (5.64):** beside "Adını değiştir" stand two more sign-only keys, "Yukarı taşı" (every row but the first; there is no key for down) and "Listeden çıkar" (not on the window's own board). Leaving the list is asked as an ordinary question: nothing is lost. Under the list one muted line says that the program opens with the first board; boards away for more than 30 days are only counted, in one muted line.
- **All boards (5.65):** a silver device for each board (`y-fleet`), at least 320 px wide, in the order of the list; a long name takes a second line in the same slot. The tag's lamp is green when the board is on, amber when it is on but was not reached, and dark when it is offline. Facts as on every plate, then at most three warnings, then the time of the picture, the keys at the foot. One sentence under the page's name says how all of them are; no main key on this page.
- **Several boards at once (5.66):** a board that is on has a box beside its tag. While one is chosen, a strip (`y-fleet__strip`) stands in the page's head and stays there while the page scrolls: how many, then the keys, `Kapat` last and in the colour of danger. What came of it stands first on each device, a tag with a lamp (amber `Yapılıyor`, green `Yapıldı`, red `Yapılamadı`, amber `Sonucu bilinmiyor` for one that was asked and did not answer) and one sentence; one sentence for all of them comes at the foot.
- **List plates (5.49):** the timed-task list is cream; processes, services and journal are silver; update history is oxblood. Programs, startup and files remain graphite. A lit plate names each list, with its row count beside it, and selected/hovered rows on silver retain dark ink over distinct light surfaces.
- **Slots and windows (5.48):** tabs and the selected inner rack page have restrained 12 px slot corners matching the word keys. Single-line text slots and time windows have round ends, multiline fields and the editor 11 px corners. Time digits use the device's light. Program chips have round ends and round removal keys. File history arrows are round sign-only keys. The event tape is sunken glass with a green lit on-period line, coloured ticks and tabular hours. Table cells and the large quick pads retain their shape.
- **Reading** (the owner, the same day: "tüm dikkatini yazı tipine, okunurluğa ve cleartyp a ver"): Hanken Grotesk, plain text at weight 450, names and keys 600, nothing under 12 px, every word at least 4.5:1 against the ground really behind it, measured with `panel/bak.mjs` and `panel/olcum.py`. A letter's shadow is one hard pixel, never a blur. Windows draws ClearType only where it knows the colour behind a letter, so a scene at rest is kept as a picture in the page's ground (`sahne.ts`); while something moves, letters are drawn grey for that moment.
- **Unlit controls (5.47):** disabled keys keep their own curve, take a darker grey cap and a plain grey legend and sign without glow. Switches and faders keep their position, with no lit run and a darker cap. Disabled words measure at least 3:1, and a key's lit legend has at least 1.5 times the unlit contrast. The measurement includes the closed select's chosen value and switch labels.
- **Colour**: the product's own tokens; lines between rows are lighter, `#E3E8EE`, round buttons and fields `#C6D0DB`. Navy is what is chosen, filled buttons, links and what is measured; green is well, amber waits, red is wrong or destructive, each with a word or an icon. Only the terminal keeps a dark ground (`--tp-term-*`), since programs choose their colours for one.
- **Panels** (`y-panel`): white, no line, 16 px corners, `--tp-shadow`; the name in navy-dark 17 px / 600 with what belongs to it on the right, no strip. 20 px between panels, 32 px at the page's sides.
- **Type**: Hanken Grotesk, 15/22 px, small 13–14 px, page names 30 px / 500 with tight spacing. IBM Plex Mono only for what the board itself writes: the terminal, logs, texts under edit. Changing numbers are tabular.
- **Buttons**: 38 px, 10 px corners, a faint shadow; filled navy for the main thing (one on a page at most), otherwise white with a grey edge, red letters for what destroys. A click moves them one pixel.
- **Motion**: colours and switches change in 160 ms, nothing else moves. Nothing moves with "reduce motion".
- **School** (`y-brand`): the logo of the theme pack (`VITE_TP_THEME`) at the top left, 72 px wide on the panel's own white, never in a box or on a colour: it is drawn for white. Beside it the school's name and "Tahta yönetimi". Beside the live screen the logo stands alone, 60 px. On the lit panel the logo is shown in one light tone on the black field of the nameplate (see **Devices**).
- **Old picture** (`LivePicture`): when the connection is lost the last picture turns grey and pale under the words "Son görüntü", so that it is never taken for a live one.
- **Tree** (`y-tree`, `ui/src/pages.ts`): 248 px, 208 px under 1240 px, white, nine areas; the page in view is a filled navy pill, the open area unfolds its pages under it along a thin line. An area is left and found again on the same page; Alt+1…9 opens it. A new page joins an area, never the list. Two areas carry a number: warnings on "Bakım", waiting updates on "Programlar". The connection's state stands at the foot, in a word. Beside the live screen it is a 92 px strip of icons over short names; the same width is `PAGES` in `src/bar.rs`.
- **Search** (`y-prompt`, `Palette.tsx`): a white field floating over the page, opened by a click or Ctrl+K; at the right stands who is at the board, with the first letter in a navy circle. It finds pages, what is on them, actions and the board's programs, with everyday words as well ("wifi", "şifre"); an address opens on the board, other text can be shown as a message, what begins with `>` is written into the terminal, where Enter is the user's. A new page or setting gets its line in `ui/src/commands.ts`.
- **Page head** (`y-head`): the page's name, one muted line under it, the page's actions on the right.
- **Control room** (`Overview.tsx`): the worst warning first, then the live picture with the five things done most under it, at its side the board's state on the instrument (`--tp-deep` round its glass), the settings turned most and what it will do next. The picture gives way on a low window, so that the five stay in sight.
- **System pages** (ADR 0029): the terminal fills the page and stays open behind the others; ready commands are only written there, Enter is the user's. Processes are 40 px table rows, acted on with the buttons above after one is chosen. Log lines carry their level as a word too, not only as a colour.
- **Scenes** (`y-scene`, `y-script`): a scene is shown as its numbered steps with the values in navy, under it one filled button; on "Genel bakış" each is a button of its own. In the editor the steps that can be added stand open as buttons, no list to unfold.
- **Events** (`y-strip`, `y-events`): the day as one line from 00 to 24, green while the board was on; marks grow from navy over amber to red, so the worst stands out without colour too. The line is hidden from screen readers, the list under it says the same in sentences. What came from here carries its request's name at the end of the row.
- **Foot** (`y-trace`): on the left what the last button really asked of the board, how it ended and how long it took; on the right the processor, memory, heat and network now, red when too high. Hidden from screen readers; results are still told in messages, and the numbers stand on "Genel bakış".
- **Files** (`y-files`): places on the left, the way to the folder and the search over the tools, the list, the preview on the right (hidden under 1360 px).
- **Settings** (`y-set`, `y-devices`): the name on the left, the control on the right; a slider always shows its value in percent and acts at once. Only what could leave the board unreadable is asked about: a new picture counts down in a dialog with the live picture and goes back by itself.
- **Messages** (`y-message`) stand at the foot of the page: plain while something runs, green when done, red until they are closed. A question before something that cannot be taken back is a dialog with "Vazgeç" first.
- **Meters**: bars of 8 px; navy, amber from 85 %, red from 95 %, always with a sentence. The processor is the last three minutes as a line on a fixed 0–100 % scale.

## 10. Checklist for every visual change

1. Only tokens from §2; no new colour, font or library (ADR for a new one).
2. Text contrast as in §2.
3. Every element that appears with a screen gets `data-reveal`; other motion goes through `motion.ts`.
4. Check 390 × 844 and 320 px wide, reduced motion, and the empty, loading and error states.
5. Turkish: exact strings in `packages/theme/src/strings.ts`, careful spelling. Sentences, hints and headings address the teacher with "siz"; buttons use the bare verb stem as official software does ("Kaydet", "Onayla", "Tahtaya bağlan"); step labels are nouns ("Kod okutma", "Ad", "Onay"). One screen never mixes a "siz" heading with the same verb as a button.
