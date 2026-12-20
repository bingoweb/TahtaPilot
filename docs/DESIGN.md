# Design: formal and institutional

> Decided on 2026-12-16 (ADR 0022: the user asked for a formal, corporate look for teachers, without metaphors or concepts). Binding for the phone, the lab page and everything the board shows of TahtaPilot. It replaces "Gece uçuşu" (ADR 0021) and every colour, font and motion value written in cards before that date. Asset mechanics (`<Icon>`, the asset test) stay in `docs/VISUAL.md`.

## 1. Principles

TahtaPilot looks like a school's official software: calm, orderly, trustworthy. A navy title band with a thin red rule, a light page, white panels with grey title strips, tables and plain lists. No scenes, no metaphors, no decorative motion, no playful type. The teacher is addressed formally with "siz".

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
- Page title 20–22 px / 600; panel title strips 13 px / 600, uppercase, letter spacing 0.05 em, navy-dark; body 15–16 px / 400, line height 1.45; buttons 15–16 px / 600.
- `--tp-font-hand`: Playpen Sans for the developer's signature only.
- Numbers that change (time, volume, progress, codes): `tabular-nums`.

## 4. Sizes

- Touch targets at least 48 px (`--tp-touch-phone`); main buttons 50 px.
- Radii: `--tp-radius` 6 px (panels, sheets), `--tp-radius-small` 4 px (buttons, fields, chips).
- Phone column at most 520 px; supports 320 px width; safe-area insets on every edge.
- Shadows only `--tp-shadow` (one soft line under panels) and a stronger one for dialogs.

## 5. Components (phone, `apps/kumanda/src/app.css`, prefix `k-`)

- **Title band** (`k-top`): navy-dark, 3 px red bottom rule; the school mark outlined in white, a small muted label ("TahtaPilot · Sınıf kumandası") over the board's name.
- **Status bar** (`k-statusbar`): white strip under the band, "Bağlantı durumu" and a status chip (`k-chip`: green connected, amber connecting, red off).
- **Panels** (`k-card`, `k-pad`, `k-screen`): white, 1 px line, a grey title strip (`k-panel-head`, `.k-title`).
- **Screen** (`k-screen`): the board's picture 16:9 in a panel; the time under it; "Canlı izle" outlined; live adds a red edge and a red dot.
- **Pad**: the program in front, previous/next as two large buttons (next is navy), other keys in a bordered three-column grid.
- **Dock** (`k-dock`): a white full-width bar with four tabs (Tahta, Pencereler, Sistem, Geçmiş) and a navy square send button; the active tab is navy with a top rule.
- **Send sheet** (`k-sheet`): a navy title strip and a plain list (`k-tile`): icon, name, one line of note and a chevron.
- **Sending card** (`k-sending`): a white card with a navy progress line; green when opened, red when failed.
- **States** (`StateMark`): an icon in a bordered square with a title and one sentence.
- **Pairing**: a three-step indicator (`k-steps`), numbered instructions, a summary table (`k-summary`: phone name, school, state, date) and four code cells (`k-code`); a wrong code outlines them red.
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

- **Pairing screen** (`board/tahtapilot-masaustu/assets/baglan-afis.html` → `.png`, 1600 × 900): the same navy band with a red rule, "Telefonu tahtaya bağlayın", three numbered steps in a white list, the QR card (white) at x 920, y 150, side 600, and "Kod kendiliğinden yenilenir." The QR modules are navy-dark (`qr.rs`). Changing it: edit the HTML, render it with headless Chrome at 1600 × 900, keep the card's place or update `CARD_*` in `qr.rs`; the tests check the card is white and the code lands in it.
- **Menu icons** (`board/tahtapilot-masaustu/menu/icons`): 64 px navy squares with a white phone outline and a white round badge: a QR and a green tick (connect), a red square (end control), a red cross (forget phones).
- **Notifications**: plain sentences in the "siz" form.

## 8. Lab page (`apps/kumanda/src/lab/lab.css`, prefix `lab-`)

An administration panel with the same tokens and font: the board list is a panel under a navy title band; the selected board has a navy left rule on navy-soft; online is a green dot. The screenshot and the commands are white panels; the first key (screenshot) is navy; live turns red. Results are panels with grey title strips; monospace only for ids, versions and JSON.

## 9. Management screen on the computer (`computer/tahta-ekran/ui`, prefix `y-`, ADR 0025)

The owner's decisions of 2026-12-19 ("bir tık hacker") and 2026-12-20 (a radical redesign, then "tamamen hacker felsefesi ve gotik ürkütücü") give this screen a look of its own (ADR 0037, 0038): a terminal in a crypt, that one can still read. It holds here only; the phone, the lab and the board keep §1–§8. Tokens are in `ui/src/terminal.css` (palette measured with `renk.py`, gate GEÇTİ), and `src/paint.rs` draws what lies over the live screen in the same colours.

- **Colour**: black, blood and bone. Letters are bone (`#E9DFC9`) on black; what is chosen and a filled button are blood (`--tp-blood`, `#A80F1C`), icons and links its lighter tone (`--tp-lit`). Since red is everywhere, danger is never only a red word: a surface of the brightest red (`--tp-red`) under black letters, with an icon and a sentence. In lists of logs and events what is ordinary has a bone icon. Moss green is well, candle yellow waits, what is measured is bone.
- **Lines, not cards** (`y-panel`): a part is a one-pixel line with its name, and what belongs to the name, standing in the line. Corners are bitten out (`corner-shape: scoop`, square where the engine cannot); a red glow only round a dialog. Rows are parted by dashed lines. No cross and no religious sign.
- **Type**: Iosevka for everything (16/24 px, small 14/20 px), so that all letters stand on one 8 px grid. Jacquard 24 (`--tp-black`), blackletter made of points, only at 43 px and only for the brand and a page's name; never for a number, a button or a question. Words stay plain Turkish; no English jargon for the look's sake.
- **Keys**: buttons are flat keys with a 3 px lower edge that goes when they are held; one filled button on a page at most besides what is chosen. Sliders, switches, boxes and lists are blocks.
- **Motion**: what appears is printed, in steps (`steps()`), never glides; the brand's cursor and the eye are the only things that blink. Blood drips from the top line once, when a page opens. Nothing moves with "reduce motion".
- **Eye** (`Eye.tsx`, `eye.ts`): at the foot of the tree, drawn in letters; it watches the pointer while the board is connected and shuts when the connection is lost. Hidden from screen readers, under 860 px of height and beside the live screen; the word under it says the same.
- **Signature** (`LivePicture`, `letters.ts`): the live picture on "Genel bakış" comes out of its letters; when the connection is lost it goes back to them under the words "Son görüntü", here and there drawn out downwards (`run`), so that an old picture is never taken for a live one.
- **Tree** (`y-tree`, `ui/src/pages.ts`): 216 px, 192 px under 1240 px, the darkest surface, nine areas; the open one unfolds its pages under it. An area is left and found again on the same page; Alt+1…9 opens it. A new page joins an area, never the list. Two areas carry a number: warnings on "Bakım", waiting updates on "Programlar". The connection's state stands at the foot, in a word. Beside the live screen it is a 92 px strip of icons over short names; the same width is `PAGES` in `src/bar.rs`.
- **Command line** (`y-prompt`, `Palette.tsx`): the top line says where one is, `tahta:~/ayarlar/ses-ve-ekran#`, and is opened by a click or Ctrl+K. It finds pages, what is on them, actions and the board's programs, with everyday words as well ("wifi", "şifre"); an address opens on the board, other text can be shown as a message, what begins with `>` is written into the terminal, where Enter is the user's. A new page or setting gets its line in `ui/src/commands.ts`.
- **Page head** (`y-head`): the page's name in blackletter, one muted line under it, the page's actions on the right.
- **Control room** (`Overview.tsx`): the worst warning first, then the live picture with the five things done most under it, at its side the board's state, the settings turned most and what it will do next. The picture gives way on a low window, so that the five stay in sight.
- **System pages** (ADR 0029): the terminal fills the page and stays open behind the others; ready commands are only written there, Enter is the user's. Processes are 40 px table rows, acted on with the buttons above after one is chosen. Log lines carry their level as a word too, not only as a colour.
- **Scenes** (`y-scene`, `y-script`): a scene is shown as the listing it is, numbered lines with the values in red, under it one filled button; on "Genel bakış" each is a button of its own. In the editor the steps that can be added stand open as buttons, no list to unfold.
- **Events** (`y-strip`, `y-events`): the day as one line from 00 to 24, lit while the board was on; marks grow from bone over amber to red, so the worst stands out without colour too. The line is hidden from screen readers, the list under it says the same in sentences. What came from here carries its request's name at the end of the row.
- **Foot** (`y-trace`): on the left what the last button really asked of the board, how it ended and how long it took; on the right the processor, memory, heat and network now, red when too high. Hidden from screen readers; results are still told in messages, and the numbers stand on "Genel bakış".
- **Files** (`y-files`): places on the left, the way to the folder and the search over the tools, the list, the preview on the right (hidden under 1360 px).
- **Settings** (`y-set`, `y-devices`): the name on the left, the control on the right; a slider always shows its value in percent and acts at once. Only what could leave the board unreadable is asked about: a new picture counts down in a dialog with the live picture and goes back by itself.
- **Messages** (`y-message`) stand at the foot of the page: plain while something runs, edged in green when done, red until they are closed. A question before something that cannot be taken back is a dialog with "Vazgeç" first.
- **Meters**: blocks of 8 px; bone, amber from 85 %, red from 95 %, always with a sentence. The processor is the last three minutes as columns of lamps on a fixed 0–100 % scale.

## 10. Checklist for every visual change

1. Only tokens from §2; no new colour, font or library (ADR for a new one).
2. Text contrast as in §2.
3. Every element that appears with a screen gets `data-reveal`; other motion goes through `motion.ts`.
4. Check 390 × 844 and 320 px wide, reduced motion, and the empty, loading and error states.
5. Turkish: exact strings in `packages/theme/src/strings.ts`, careful spelling. Sentences, hints and headings address the teacher with "siz"; buttons use the bare verb stem as official software does ("Kaydet", "Onayla", "Tahtaya bağlan"); step labels are nouns ("Kod okutma", "Ad", "Onay"). One screen never mixes a "siz" heading with the same verb as a button.
