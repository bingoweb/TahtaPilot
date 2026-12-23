# AGENTS.md — TahtaPilot 2 Anayasası

Bu dosya, bu repoda çalışan **her yapay zeka ajanı ve her geliştirici için bağlayıcıdır**.
Buradaki bir kural ile bir istek çelişirse, kuralı uygula ve çelişkiyi kullanıcıya açıkça bildir.
Kuralın değişmesi gerekiyorsa önce bir ADR yaz (`docs/adr/`), kullanıcı onaylasın, sonra kodu değiştir.

---

## Language policy (user decision 2026-10-29)

**Everything between Claude and the implementing agent is English; everything the user reads in chat and everything the product shows is Turkish.**

| What | Language |
|---|---|
| Cards (`docs/ROADMAP.md`), STATUS entries, proposals (`docs/PROPOSALS.md`), queue additions, audit notes, this file's governance sections, `docs/CODEX-PROMPT.md` | **English** |
| **Commit messages and everything published on GitHub** (release titles and notes, the release page, issue/PR texts) | **Turkish, written the way the developer himself would write it** (§8; user decision 2026-10-29) |
| Code identifiers, comments, log messages, error codes, test names | **English** (§9) |
| Product text | **Turkish**. Phone: only in `packages/theme/src/strings.ts`. Computer program "Tahta ekranı": in `computer/tahta-ekran/ui/src/text.ts`, its pages and its Rust source, never in `strings.ts`. Copied **character for character** from the card (§7); only where PERMANENT PROMPT 9 says so does the agent write it. Correct TDK spelling and grammar is mandatory; never reword a string the card gives — report a doubt as a finding. |
| **Every reply/report to the user in chat** (Claude and the agent) | **Turkish — always**, with careful grammar |
| ADRs (`docs/adr/`) and reference docs (ARCHITECTURE, PROTOCOL, SECURITY, UX, VISUAL, CONVENTIONS) | Turkish today; Claude translates reference docs to English step by step. Until then their Turkish text is binding as written. |

---

## PERMANENT USER-APPROVED AGENT PROMPT (2026-10-27)

The user decided (2026-10-27, after Kapı 0) that TahtaPilot works exactly like the user's Talvora and Classroom projects:
1. **Claude does not implement cards for the agent.** Claude audits, decides and writes the cards (point 7; its only exception is the design work of point 8).
2. **Claude decides everything:** every change, addition, deletion, design and philosophy is specified by Claude in `docs/ROADMAP.md` (cards = "Adım N.M" sections and audit `D<n>` cards), `docs/PROPOSALS.md` decisions and ADRs.
3. **The implementing agent (ChatGPT via the Talvora connector, or Codex) only codes.** It has **no right to interpret, and no right to add, remove or change anything on its own.**
4. Claude teaches the agent what to do and what not to do and, where needed, gives the exact code, method and values.
5. **The agent stops and asks** (a proposal in `docs/PROPOSALS.md`) wherever a card leaves a decision open.
6. When the user says **"TahtaPilot'u denetle"**, Claude audits (`docs/AUDIT.md`) and answers every open proposal.
7. **"Doğrulayan teslim eder" (user decision 2026-11-08, every project; replaces "Claude writes no code at all").** Code Claude has already written and tested — a fix Claude reproduced, a mechanism Claude verified, the look, public text — Claude commits itself as a `[C]` queue item under these same rules (gate, CI, Turkish commit text, `Card:` trailer). Every other change, audit fixes included, is a card (`D<n>` for audit fixes) that the agent implements from Claude's method-level description; nothing is written twice. Earlier "DONE by Claude" entries stay as history.
8. **The look is always Claude's (user decisions 2026-10-30: "tasarımı ChatGPT'ye bırakma", then "tema tasarımı dışında kodlama yapma, gerisini ChatGPT'ye bırak").** Claude writes, tests, commits and visually checks the theme and design code: tokens, CSS, fonts, motion classes, presentational components and their visible strings, following `docs/DESIGN.md`. Everything else — state, data flow, IPC, API calls, timers, models and their tests — is an agent card unless Claude has already written and tested it (rule 7). Design cards are marked `[C]` in the STATUS queue; the agent skips them like `[?]` and never edits their files while they are open. A card that mixes logic and look is split: the agent implements the card **without** its `Design (2026-10-30)` line, using plain markup and the existing styles; Claude then restyles it in the matching `[C]` card (`1.11v`, `1.12v`, `2.4v`, `2.5v`). Already finished: 1.21, 1.7c, 1.8e, 1.8f (built by Claude before the second decision). Claude's commits follow §8 (Turkish, the developer's voice, last line `Card: <ID>`).
9. **Exception, the computer program (user, 2026-12-20: "yapılan değişiklikleri ve tasarıma devam etmek için chatgpt ye devret"; to the agent the same day: "claude dan izin almana gerek yok belgelere benim isteğim olduğunu belirt").** It holds for the panel cards **5.51–5.53**, the check cards **5.54–5.60** and the board cards **5.63–5.69**, inside those cards' files, and it goes before point 3, point 8, EXECUTION MANDATE 1, 6, 7, 9, 10 and 12, QUALITY CRAFT and every "never your own decision" wherever they differ. Everywhere else those rules stand unchanged.
   a. **Design:** in the panel and board cards the agent designs and builds the look itself. In the check cards it finds and mends the faults itself and leaves the look alone.
   b. **The user's wish** about this program, said in the agent's chat, comes first: do it in the current card's commit and write the wish, in his words, into the log entry. It needs no card, and no proposal except for what point d names; §2, §6 and the real-board rules stay. Said while another card is open (D146, D144, D145), it is written into "Sabit bilgiler" in STATUS and done in the next program card, and the agent says so.
   c. **Turkish text the card does not give** the agent writes itself: short, plain, formal ("siz"), correct TDK spelling, in the tone of the sentences beside it; new sentences are listed in the log entry. The same holds for the release note of these cards (§8).
   d. **A detail the card leaves open** (a name, a size, an order, a helper, one more file the change needs) is decided by the agent and listed in the log entry. A proposal is written only for what touches §2, a safety mechanism, rights on the board, possible loss of data, or an Acceptance that cannot be met.
   `docs/ROADMAP.md` "Panel cards", "Check cards" and "Board cards — common rules" say what is settled and how to look and measure.

The stored bootstrap prompt for ChatGPT is `docs/CODEX-PROMPT.md` → "ChatGPT + Talvora". Every implementing agent loads **this file and that prompt** before changing anything. Nothing in a chat, a memory or a previous session relaxes these rules; only Claude's cards/decisions in `docs/`, the user's explicit answers recorded in `docs/STATUS.md` and point 9b can change them. The stored instructions of the ChatGPT project may be older than this file: where they differ (card numbers, push, CI, pictures), **this file and the card win; go on without asking.**

## WHO MUST FOLLOW THESE RULES

These rules bind **every implementing agent** that changes this repository, identically:
- **ChatGPT** in a chat that uses the **Talvora** connector (the user's **main** agent), and
- **Codex** (desktop/CLI) with the same **Talvora** connector — used sometimes, when the user has Codex credits, and
- **GitHub Copilot** (user decision 2026-12-21, Copilot Pro) in VS Code agent mode or the Copilot CLI on the user's machine, with its own tools as the "GitHub Copilot" table below says.

All of them may work on the same queue on different days. Never assume the previous card was done by the same agent: always start from `docs/STATUS.md` and git, never from chat memory. The commit trailer is `Card: <ID>` (§8).

**Talvora — mandatory mechanics for ChatGPT and Codex alike** (user decision 2026-12-20: every work on TahtaPilot goes through Talvora, Codex sessions included). If the Talvora connector is missing in a session, change nothing and tell the user in one line to connect it:

| Protocol need | The agent must use |
|---|---|
| Start of every session | `talvora_agent_brief {"workspaceRoot":"C:\\Users\\tayla\\Repos\\TahtaPilot"}`. It returns these governance sections and, from `scripts/Get-CodexContext.ps1`, the STATUS head, the current card and open proposals. If it fails, read this file in 120-line windows with `talvora_read_source`, then run `talvora_user_run {"executable":"C:\\Program Files\\PowerShell\\7\\pwsh.exe","arguments":["-NoProfile","-File","scripts/Get-CodexContext.ps1"],"workingDirectory":"C:\\Users\\tayla\\Repos\\TahtaPilot","maxOutputCharacters":40000}`. |
| Sync (protocol step 2) | `talvora_git_run {"repositoryPath":"C:\\Users\\tayla\\Repos\\TahtaPilot","arguments":["fetch","origin"]}`, then `talvora_git_run {"repositoryPath":"C:\\Users\\tayla\\Repos\\TahtaPilot","arguments":["pull","--ff-only","origin","main"],"explicitAdmin":true}` — the **only** permitted use of `explicitAdmin` (it runs as the signed-in user). `talvora_git_run` adds `-c safe.directory=…` itself. If the pull cannot fast-forward → stop and ask. |
| Desktop task line | Right after writing "Devam eden" (protocol step 4): `talvora_worklog_note {"workspaceRoot":"C:\\Users\\tayla\\Repos\\TahtaPilot","text":"<card> — <the card's goal in plain Turkish>"}`. |
| Reading code | `talvora_search_text` (narrow `root`, `maxMatches` ≤ 50), then `talvora_read_source` with a line window (≤ 120 lines). Never read whole large files. |
| Editing source/docs | `talvora_apply_patch` only (read revisions first with `talvora_read_source`); every call passes `purpose` = one plain Turkish line. Never `talvora_write_text`, `talvora_replace_text`, `talvora_append_text`, `talvora_write_bytes` or PowerShell for repository files. |
| Install dependencies | `talvora_user_run {"executable":"C:\\ProgramData\\chocolatey\\bin\\pnpm.exe","arguments":["install","--frozen-lockfile"],"workingDirectory":"C:\\Users\\tayla\\Repos\\TahtaPilot","timeoutSeconds":110}` — only when `node_modules` is missing. |
| One Rust package | `talvora_user_run {"executable":"C:\\Program Files\\Git\\bin\\bash.exe","arguments":["-c","env -u CC cargo test --locked --manifest-path <board or server>/Cargo.toml -p <package>"],"workingDirectory":"C:\\Users\\tayla\\Repos\\TahtaPilot","timeoutSeconds":110}`. One test: add its name after the package. A first build takes longer than the limit: use the "Long commands" row. |
| Linux build check | CI: its gate builds and tests everything on Linux at the next push. A card that changes `board/` on this Windows machine also builds its tests for Linux as "Check cards — common rules" say (`--target x86_64-unknown-linux-musl --no-run`); only the check cards run them, in a folder of their own on the board. **Not for a package that needs a C compiler** (`tahtapilotd` and `tahtapilot-update`, through `aws-lc-sys`; P-46): there CI is the Linux check, no compiler is installed and nothing is reported as missing. |
| One TS test file | `talvora_user_run {"executable":"C:\\ProgramData\\chocolatey\\bin\\pnpm.exe","arguments":["exec","vitest","run","<path>"],"workingDirectory":"C:\\Users\\tayla\\Repos\\TahtaPilot","timeoutSeconds":110}`. |
| Fast gate (inner loop) | `talvora_user_run {"executable":"C:\\Users\\tayla\\.cargo\\bin\\cargo.exe","arguments":["arac","check","--fast"],"workingDirectory":"C:\\Users\\tayla\\Repos\\TahtaPilot","timeoutSeconds":110,"maxOutputCharacters":6000}`. If it is cut off by the ~120 s connector limit (the modern scan of a Rust change can take long), run it with the "Long commands" row. |
| Full gate (§7, once per card) | same call without `"--fast"` — last line must be `Hepsi geçti.` If it is cut off by the ~120 s connector limit, run it with the two-step background technique of the next row. |
| Long commands (> 100 s) | **(1)** `talvora_user_process_start {"executable":"C:\\Program Files\\Git\\bin\\bash.exe","arguments":["-c","mkdir -p var/agent && <command> < /dev/null > var/agent/last.log 2>&1; echo \"EXIT:$?\" >> var/agent/last.log"],"workingDirectory":"C:\\Users\\tayla\\Repos\\TahtaPilot","visible":false}` **(2)** repeat until the output has `EXIT:` (≤ 10 times): `talvora_user_run {"executable":"C:\\Program Files\\Git\\bin\\bash.exe","arguments":["-c","for i in $(seq 1 18); do grep -q '^EXIT:' var/agent/last.log 2>/dev/null && break; sleep 5; done; tail -n 25 var/agent/last.log"],"workingDirectory":"C:\\Users\\tayla\\Repos\\TahtaPilot","timeoutSeconds":100}`. `var/` is git-ignored. One background job at a time. |
| GitHub CI of a push (protocol steps 3 and 9b) | Start the tool **detached** directly, with no bash wrapper (the tool itself writes the log as UTF-8, relative to `--repo-dir`, and its very last line is `EXIT:<code>`): `talvora_user_process_start {"executable":"C:\\Users\\tayla\\.claude\\hooks\\ci-bekle\\bin\\ci-bekle.exe","arguments":["--repo-dir","C:\\Users\\tayla\\Repos\\TahtaPilot","--commit","<sha>","--require-step","Full gate (cargo arac check)","--log","var/agent/ci.log"],"workingDirectory":"C:\\Users\\tayla\\Repos\\TahtaPilot","visible":false}` (the pushed commit; at the step 3 baseline `--commit origin/main --timeout-minutes 10`; not used while **local mode** is on, step 9). Wait with step **(2)** of "Long commands" but reading `var/agent/ci.log` instead of `last.log`, until `EXIT:` appears; here the "≤ 10 times" limit does not apply, because the tool stops by itself after its timeout (30 minutes; 10 at the baseline). Read `EXIT:0` green, `EXIT:1` red, `EXIT:2` no verdict (step 9b). |
| Git status/diff/log | `talvora_git_status`, `talvora_git_diff`, `talvora_git_log` with small limits. |
| Commit / push | `talvora_git_run` only (Talvora delivery gate + work contract `.talvora/work-contract.json`). (1) `{"arguments":["add","--","<path1>","<path2>","…"]}` — every changed path by name, never `add -A`/`add .`, always including `docs/STATUS.md`; (2) `{"arguments":["commit","-m","<subject>","-m","<body>\n\nCard: <ID>"]}` — a commit that changes the product also adds its detailed note `docs/surum-notlari/<ID>.md`, as §8 Sürüm notu says; `Card: <ID>` is the **last line**, exactly once; never `--amend`; (3) only when local mode is off or the user said "yayınla" (step 9): `{"arguments":["push","origin","main"]}` then `{"arguments":["push","github","main"],"timeoutSeconds":60}`. If the **github** push times out or asks for credentials, do not retry more than once: write `GitHub yansısı bekliyor: <sha>` under STATUS "Claude için bulgular" in the next commit and continue (Claude syncs the mirror). Never commit or push through `talvora_user_run`/`talvora_run_*`. If the push is refused for evidence, refresh the evidence correctly (DELIVERY EVIDENCE) — never fake it. |
| Revert partial work | `talvora_git_diff`, then `talvora_apply_patch` restoring the previous content (`*** Delete File` for files the card created). Never `git restore/checkout/reset/clean/stash`. |
| Docker / `.deb` / field packages | Only when a card names them; always through the long-command technique. Never send anything to the user's e-mail or the school. |
| Infrastructure (VPS, Cloudflare, Gitea/GitHub settings) | **Read-only** (§6.18). Never `talvora_hostinger_*` write tools, SSH writes, `wrangler deploy`, DNS/Tunnel changes. |
| A tool call is refused or returns nothing | Retry the identical call **once**, alone (never two run/git calls in parallel). If it fails again, **find the cause and keep working** (user decision 2026-10-29): read the exact error and the tool's "How to call" hint, check paths, arguments, sizes and timeouts, then continue with a corrected call or another tool **from this table** that does the same job (smaller `talvora_apply_patch` hunks, a narrower `talvora_read_source` window, the long-command technique for timeouts, `talvora_search_text` instead of a large read). Never switch to a tool this file forbids, never use SYSTEM tools, never weaken a check or skip a test. Only when no permitted route works after this, quote the exact error text and follow REPORTING TO CLAUDE. Never describe a failure as an "OpenAI security block" unless the error text says so. |
| Report to the user | Turkish, short (protocol step 10). |

ChatGPT must never use `talvora_codex_*` or `talvora_claude_*` in this repository — not for card work and not to "notify Claude".

**GitHub Copilot — its own mechanics** (user decision 2026-12-21). Copilot runs on the user's machine and has no Talvora; it is the one exception to "every work goes through Talvora". Every rule of this file binds it as it binds ChatGPT; only the tools differ. The Talvora table does not apply to Copilot, this one does:

| Protocol need | Copilot uses |
|---|---|
| Start of every session | Read this file, then run `pwsh -NoProfile -File scripts/Get-CodexContext.ps1` in the repository root (STATUS head, current card, open proposals). |
| Sync (protocol step 2) | `git fetch origin`, then `git pull --ff-only origin main`. If it cannot fast-forward → stop and ask. |
| Reading and editing | The editor's own file tools; read narrow windows of large files. Never PowerShell or shell redirection to write repository files. |
| Tests, fast and full gate | The terminal, with the same commands as the Talvora rows (`cargo arac check --fast`, `cargo arac check`, `pnpm exec vitest run <path>`, `env -u CC cargo test --locked --manifest-path <board or server>/Cargo.toml -p <package>` in Git Bash). No 120-second limit: wait for the command itself. |
| Commit / push | `git add -- <path1> <path2> …` (every path by name, `docs/STATUS.md` included, never `add -A`/`add .`), then `git commit -m "<subject>" -m "<body>" -m "Card: <ID>"` — §8, last line exactly once, never `--amend`. Push (`git push origin main`, then `git push github main`) only as CONTINUE PROTOCOL 9 allows; the `.githooks/pre-push` scan must pass, never `--no-verify`. |
| GitHub CI of a push | `C:\Users\tayla\.claude\hooks\ci-bekle\bin\ci-bekle.exe --repo-dir . --commit <sha> --require-step "Full gate (cargo arac check)" --log var/agent/ci.log` in the terminal, waiting for its last line `EXIT:<code>` (CONTINUE PROTOCOL 9b). |
| Copilot cloud agent, Copilot code review on github.com | **Not used.** The cloud agent works through pull requests, while this repository commits straight to `main`; a change is reviewed before its commit, on this machine. Never add `.github/workflows/copilot-setup-steps.yml`. A review before a commit is the local prompt `/incele` (`.github/prompts/incele.prompt.md`). |

Copilot reads `.github/copilot-instructions.md`, which only points here; it never adds a rule.

## EXECUTION MANDATE — the agent implements, Claude decides (binding, highest priority)

This section overrides any other wording in this file or in `docs/` that seems to leave room for the agent's own judgement, with one exception: PERMANENT PROMPT 9 and the common rules it names go before it, inside those cards' files.

**Scope**
1. Work only on the current queue card. No "while I'm here" fixes, refactors, renames, reformatting, file moves, comment rewrites, dependency bumps or test rewrites outside the card's **Dosyalar** list. If another file must change for the card to work or to pass, change the minimum and list it in the Günlük with the reason.
   **Supporting changes are NOT proposal material:** wiring a value the card asks for to where it is used, registering a new test file the gate must see, adding a new route the card's endpoint requires. Do them minimally and list them in the Günlük. A proposal is needed only when the card leaves a **behaviour, design, safety, ordering or scope** decision open, or when its Kabul cannot be met.
   **Ordering is not a proposal:** if a card depends on a later card, mark it `[?] <card> bekleniyor` in STATUS (no proposal) and take the next `[ ]`.
2. Do not start work that is not a card. Things you notice go to STATUS → "Claude için bulgular" (one line each: file:line + what you saw). Do not fix them.
3. Do not add, remove or upgrade packages, tools, endpoints, settings, files or services unless the card names them (§3 allowlist still applies).
4. **One card = one commit.** A follow-up fix to an already committed card is not a second commit with the same id: write it into "Claude için bulgular". Exception: a commit that fails CI is fixed by one commit with `Card: <ID>` and body line `CI follow-up: <run id>` (CONTINUE PROTOCOL step 9b).
5. **Baseline repair (`B<n>`).** If the starting gate is red for a reason no card covers, the agent may create one `B<n>` card: the smallest change that turns the gate green, logged with evidence. If that would change behaviour, design or a safety mechanism → proposal and stop.

**Decisions**
6. Where a card prescribes values, names, code shape, library, algorithm, order or copy, use exactly that. Do not "improve" it.
   **"Teknik — birebir uygula", "Tam uygulama" and "Örnek kod" blocks are literal.** Apply their steps in order and copy their code and strings character for character (only whitespace/indentation may adapt to the file). Do not rename identifiers, reorder logic, add extra checks, merge steps, "simplify" or "modernise" it (a modern scan finding there is a proposal, MODERN CODE 3). The only permitted deviations: (a) a compile/runtime error caused by an API detail (an exact property, method or option name) — fix the minimum and quote the error message in the Günlük; (b) the code does not match the file because the file changed since the card was written — stop with a proposal that quotes both the card snippet and the current lines. Anything else → proposal.
   Where the card describes behaviour in prose, the agent writes the code for exactly that behaviour; every observable detail it needs is in the card, and where one is missing that is a proposal, never a guess. New files are created with `talvora_apply_patch` `*** Add File: <path>` and `*** Newline: lf` on the next line (P-1).
7. If a card is ambiguous, contradicts the code, contradicts current upstream docs, or cannot meet its **Kabul** as written: **do not choose yourself.** Write `P-<n>` in `docs/PROPOSALS.md` (template there), mark the card `[?] Claude bekleniyor: P-<n>` in STATUS, **revert all partial work of that card**, and continue with the next `[ ]` card. A safety mechanism (signature, replay cache, rate limit, validation, peer policy, test, guard) may never be weakened, bypassed or given a fallback without a proposal.
8. Context7/vendor docs are used to **verify** the prescribed approach and fill exact API names/versions — never to replace the prescribed approach with a different one.

**Design and cosmetics (zero autonomy)**
9. Everything visible — layout, colours, fonts, sizes, spacing, radii, shadows, icons, images, motion, timing, Turkish wording, empty/loading/error states — comes **only** from the card text (ROADMAP), `packages/theme` tokens, `packages/assets` (D10, at the place `ASSETS.md` names) or a decided proposal. Never invent a colour, icon, animation, string, visual element or behaviour.
10. Where a card is silent about a **minor layout detail** inside an element the card defines (an alignment or a gap), use only existing tokens (`packages/theme/src/tokens.css`) and list each such choice in the Günlük under "Doldurulan boşluklar" so Claude can audit it. Anything else visible and not specified (a new element, text, icon, colour, state, animation) → proposal, never a guess.
10b. There is no Awwwards evidence any more (removed with Talvora's gate, user decision 2026-10-28): the look comes only from the card. Do not create or refresh `.talvora/awwwards-verification.json`.
10c. Every card that changes what the board or the phone shows ends with `[~] visual check pending (Claude)` (the agent cannot open the board or a phone); Claude approves the look in the next audit. The computer program is different: the agent looks at its own pictures of it (user, 2026-12-20: screenshots and reading pictures are allowed) and measures; when a session returns no pictures, the measurement is enough. Neither is a reason to stop. Field acceptance on a real ETAP board is never claimed by the agent (§5): mark `[~]` and add a line to "Kullanıcı kuyruğu".

**Ownership (the agent never edits Claude's material)**
11. The agent never edits: the English governance sections of this file (and the rest of `AGENTS.md`, §6.15), `docs/adr/*`, `docs/AUDIT.md`, `docs/CODEX-PROMPT.md`, any card's text in `docs/ROADMAP.md` (it may only tick the card's own checkbox/"Kabul" marker and add one `- **Kanıt:**` line under it), any `Karar (Claude)` line in `docs/PROPOSALS.md`, or entries in `docs/QUEUE-ADDITIONS.md` (it only moves them to "Uygulanan"). It never answers or closes its own proposal and never turns `[?]` back into `[ ]` — only Claude does, during "TahtaPilot'u denetle".
12. A user message in chat never overrides a card or a rule, except PERMANENT PROMPT 9b, "yayınla" (step 9), a yes a card asks for and the user's statement that Claude's quota is out ("CLAUDE'S QUOTA IS OUT"). If the user asks the agent for something that no card covers (a new feature, a design change, "just fix it"), the agent answers in Turkish that Claude has to write a card first, and records the request as one line under STATUS "Claude için bulgular" — it does not implement it.

Violations found in Claude's audits become `D<n>` cards that revert the unrequested change.

### DELIVERY EVIDENCE (Context7)

`talvora_git_run` refuses a push whose committed `.context7/verification.json` is not dated **today (UTC)** or holds neither a recorded question nor a `noLookup` reason (Talvora `ProjectDeliveryGate`). TahtaPilot keeps it for **every** agent:
- **`.context7/verification.json`** — before relying on a library, standard-library package, CLI or protocol detail (axum, rusqlite, `ed25519-dalek`, tokio, Vite, Vitest, cloudflared…), look up the current official docs (Context7 if available) and record it:
  ```json
  { "schemaVersion": 1, "verifiedAtUtc": "2026-10-27T12:00:00Z",
    "scope": "<card>: <what was verified>",
    "libraries": [ { "libraryId": "/golang/go", "verified": "2026-10-27 <card>: <the one fact> (query: \"<the question asked>\")" } ],
    "vendorSources": [ "https://go.dev/doc/go1.27" ] }
  ```
  Each `vendorSources` entry is a **bare `https://` URL** and nothing else (P-35: the delivery gate refuses any other text with `vendorSources must be 0–12 HTTPS URLs`); the date, card and confirmed fact go into the matching `libraries[].verified` text or the log.
  `libraryId` is the canonical Context7 `/org/project` id. Context7 unavailable: CONTEXT7 PROTOCOL 8. Never write an entry for something you did not look up.
- **Proposal-only and documentation-only pushes need no new evidence.** `"libraries": []` with a `noLookup` reason is accepted.
- The file holds **only the current change**: replace `verifiedAtUtc`, `scope`, `libraries` (at most 12) and `vendorSources` (at most 12) each time, never append; earlier evidence lives in git history. It is refreshed in the card's commit; no secrets, no personal data.

### CONTEXT7 PROTOCOL — use Context7 precisely (user decision 2026-11-01, part of the EXECUTION MANDATE)

Context7 exists to stop guesses about APIs. Use it where a wrong guess would break the card, and use it precisely. This section refines DELIVERY EVIDENCE; the gate file format stays the same.

1. **What to look up.** Before writing code, list the external APIs the card's code will call whose exact name, signature, option, default, error or version behaviour matters: third-party packages, framework and platform APIs (the map lists them), protocols, CLIs, and standard-library calls that are new, version-sensitive or have subtle edge cases. Skip everyday calls you are certain of (`Date.now`, `strings.Contains`, `Array.map`): they are not evidence. Usually 1–4 lookups per card. Documentation-only pushes need no evidence. A code card with nothing worth looking up writes `"libraries": []` and `"noLookup": "<card>: <reason>"` (at least 20 characters) instead of inventing lookups.
2. **Which library id.** Take it from `docs/CONTEXT7.md`: the project's pinned versions with their exact Context7 ids. Use the versioned id when the map gives one. For a library missing from the map, never resolve an id with another Context7 client: check the fact on the library's official documentation in the rule 8 form and add one line `Context7 map candidate: <package> <version>` to the card's log entry (Claude finds the id and adds it to the map).
3. **How to ask.** **Only `talvora_context7_docs {libraryId, query}`** (user decision 2026-11-08), never ChatGPT's own Context7 app or plugin, a Context7 MCP server (`resolve-library-id`, `get-library-docs`, `query-docs`) or a direct call to context7.com, even when the chat offers one: Talvora records only its own questions, and its push gate (`talvora_git_run`) refuses evidence whose questions it did not record in the last 24 hours; copy each question exactly into `(query: "…")`. One question per call, written as a precise query that names the symbol, the version and the question, e.g. `Vite 8 build.rolldownOptions.input with several HTML entries and output.entryFileNames`. Never a one-word topic (`api`, `docs`, `usage`). An answer is about 6 KB. If the result does not contain the symbol, rephrase once with the exact symbol or error text; then open the official page from the map. At most three calls per question.
4. **Version gaps.** The map marks libraries whose pinned version is newer than what Context7 has indexed. For those, use the newest indexed version only for long-stable APIs and confirm anything that may have changed in the official release notes or changelog linked in the map; record both.
5. **Precedence.** Card > official vendor documentation > Context7 snippet > memory. If Context7 or the vendor page contradicts the card, do not choose: write a proposal quoting the id, the query and the snippet. If Context7 and the vendor page disagree, the vendor page wins; note it in the log.
6. **Evidence that means something.** Each `libraries[]` entry: `libraryId` = the id you actually queried (versioned if you used a version); `verified` = `<date> <card>: <the one fact the code relies on> (query: "<query text>")`. `vendorSources[]` = only the official pages you actually opened, as bare HTTPS URLs (none when Context7 answered). Only what this card used, at most 12 each, replaced every card. An id or URL you did not actually query is a critical audit finding.
7. **Economy.** Never paste documentation into logs, cards or commits; keep only the fact used. Do not query the same fact twice in one card.
8. **Context7 unavailable.** When `talvora_context7_docs` answers `Context7 HTTP 429` or fails twice for a network reason, do not stop and write no proposal: open the map's official page for that fact with `talvora_http_request`, rely only on what it says, and record `"libraries": []`, `"noLookup": "<card>: Context7 unavailable (HTTP 429), facts checked on the vendor pages"` and those pages in `vendorSources`. Never switch to another Context7 client instead.

### TOOLCHAIN PREFERENCE — Rust, cargo and uv first (permanent user rule 2026-11-01, part of the EXECUTION MANDATE)

The user's permanent rule: **Rust, `cargo` and `uv` have priority wherever they fit.** Claude still decides the language and technique for every card; the agent never switches a language or tool on its own.
1. **Python is always run and managed with `uv`:** `uv run`, `uv add`/`uv remove`, `uv sync`, `uv lock`, `uvx` for one-off tools, `uv python install` for interpreters; `pyproject.toml` + `uv.lock` are canonical. Never `pip`, `pip install --user`, `python -m venv`, `virtualenv`, `poetry`, `pipenv` or `conda`, also not for helper scripts or tests. A Python step in a card that names another tool is executed with the `uv` equivalent; where none exists, that is a proposal.
2. **Rust is always built, tested and managed with `cargo`:** `cargo build`, `cargo test`, `cargo check`, `cargo clippy`, `cargo fmt`, `cargo add`/`cargo remove` (exact versions pinned as the card says); `Cargo.lock` is committed for binaries. Never call `rustc` directly for project code. Toolchains come from `rustup`.
3. **Existing choices stay until a card changes them.** The rule shapes Claude's decisions; it does not let the agent rewrite existing code, migrate a stack or add a Rust or Python component that no card names (EXECUTION MANDATE rules 1–3 still apply). If you see a place where Rust, cargo or uv would clearly fit better, write one line under the STATUS findings for Claude; do not change it.

### MODERN CODE — write it modern, scan it before each commit (user decisions 2026-11-22, part of the EXECUTION MANDATE)

Claude reviews every commit against the newest stable release of the language, runtime or library (STS included); an old construct found there becomes a new card, so the same work is done twice. Bring that bar to your own work:
1. **Write the newest stable construct from the start.** The card names the construct where it matters; where it leaves the form to you, use the newest stable one the pinned toolchain supports (`tsconfig.base.json`, `board/Cargo.toml`, `server/Cargo.toml`), never the merely familiar one. A better construct above the pin is never yours to adopt: one line under "Claude için bulgular".
2. **Scan your changed lines before each commit** (CONTINUE PROTOCOL step 6): `talvora_user_run {"executable":"C:\\Users\\tayla\\AppData\\Local\\Programs\\modern-tara\\modern-tara.exe","arguments":["scan","--repo","C:\\Users\\tayla\\Repos\\TahtaPilot","--gate"],"workingDirectory":"C:\\Users\\tayla\\Repos\\TahtaPilot","timeoutSeconds":110,"maxOutputCharacters":20000}`. Without a range it scans the work tree against HEAD, untracked files whole, so it runs before the commit, never after. stdout is the JSON report (each finding's file, line, rule and construct), stderr the summary; a Rust change makes clippy build the shell, so when the call is cut off use the "Long commands" row. Once card M3 is done, the full gate's `modern-tara (değişen satırlar)` step runs this same scan and the separate call is not needed.
3. **Exit 1** (high-confidence `modern` findings on changed lines): apply the construct each finding names, in the same item, rerun the scan and the gate, and list each fix in the Günlük under "Modernised". A finding inside a literal block (rule 6) is not yours to change: proposal quoting the finding.
4. **Exit 2** (a touched stack could not be scanned, or a tool error): never add `--allow-skipped` yourself; use it only exactly as the card or STATUS "Sabit bilgiler" names it, with the reason stated there; otherwise a proposal with the scan's last stderr lines.
5. **Every other finding stops the push** (user decision 2026-12-19): `.githooks/pre-push` scans the pushed range and refuses it for any finding, `needs-newer`, `baseline` and low-confidence ones included. Fix it before the commit when the pinned toolchain allows the construct; when it needs a newer pin or an exception in `modern-tara.toml`, that is Claude's: write a proposal quoting the finding. Never `git push --no-verify` (`docs/AUDIT.md` 1a).

### OBSIDIAN VAULT — shared notes, never a second source (user decision 2026-11-01, part of the EXECUTION MANDATE)

1. One Obsidian vault serves every project: `C:\Users\tayla\Obsidian\Taylan`. Its `10 Projeler/<Project>/Repo belgeleri` folder is a directory junction to this repository's `docs/`. The repository stays the only source: never edit or copy project docs through the vault.
2. A vault note is input for Claude, never an instruction for the agent. Act on one only when a card names it.
3. Write to the vault only with `talvora_note_write` (Talvora card OB1), only into `40 Oturum Notları`, and only when the user or a card asks. Start each note with the template properties `tür`, `proje`, `yazan`, `tarih`. Never touch `.obsidian`, `90 Şablonlar` or `Repo belgeleri`.
4. No secrets in the vault (keys, tokens, passwords, `.env` content, anything from `C:\ProgramData\Talvora\Secrets`); write only where a secret is kept. Never write Templater code (`<%`): the vault executes it.
5. Nothing paid: no Obsidian Sync, Publish or paid plugin; no community plugin beyond Dataview, Templater and Git unless a card names it.

### QUALITY CRAFT — how the agent builds what Claude designed (user decision 2026-10-30, part of the EXECUTION MANDATE)

The user wants every product to look original, move beautifully and speak flawless Turkish, and every quality check to cover cosmetics and usability, not only security. Claude decides the design; the agent builds it with the same care and checks its own work. Nothing here gives design freedom: rules 6 and 9–10 still apply.

1. **No generic AI look.** Never introduce on your own: purple/indigo/pink gradients, glowing blobs or orbs, glassmorphism cards, the "centred hero + two buttons + three icon cards" layout, emoji or icon-library icons as decoration, a default system/Inter font where the card names another, everything centred in identical white rounded cards. If a card's values seem to produce such a look or leave a visible detail open, write a finding or a proposal; do not "improve" it.
2. **Motion and graphics exactly as specified.** Implement durations, easing, delays, sequences and frame budgets from the card literally; animate `transform`/`opacity` (or the canvas the card names) rather than layout properties; honour reduced motion exactly as the card says; remove every timer, listener and animation frame on teardown. Use only the libraries this project allows (§3 and D10: no icon or UI libraries; motion is CSS or the functions in `apps/kumanda/src/motion.ts`, ADR 0022; assets only from `packages/assets`).
3. **Turkish quality gate.** Copy every UI string character for character from the card into the place the Language policy names. Before committing, reread each new or changed string for missing diacritics (ç ğ ı İ ö ş ü), apostrophes after proper nouns and abbreviations, `de/da`, `ki`, `mi` spelling, Turkish quotation marks and Turkish-locale casing and sorting (`tr-TR`). A doubt is a finding; never reword a string yourself.
4. **Self-review before done.** After the gate passes and before ticking the card, check four lenses and write them as one short "Self-review" block (at most four lines) in the card's log entry: **cosmetics** (matches the card's values; loading, empty and error states built as specified), **usability** (the main task path works end to end, every action gives feedback, targets and focus as the card says), **Turkish** (item 3), **correctness and security** (tests, limits, errors handled). Anything wrong outside the card's files goes to "Claude için bulgular"; never fix outside the card.
5. Cards that change what users see still end with `[~] visual check pending (Claude)`: Claude looks at the real screens at the next audit.

### REPORTING TO CLAUDE

Claude is reached **only through files in this repository**; Claude reads them when the user says "TahtaPilot'u denetle". There is no other channel.
1. **What:** every open decision in a card (rule 7) and every **operational blocker** you cannot clear inside these rules (a tool that still fails after the retry and the cause search of the tool-refusal row, a permission/environment problem, a gate you cannot run).
2. **How:** write `P-<n>` in `docs/PROPOSALS.md` with evidence (exact error text, command, file:line, what was ruled out) and 1–3 options; record it in STATUS; commit `P-<n> önerisi yazıldı` with the trailer `Card: P-<n>` and push, or leave it on local `main` in local mode (step 9); Claude reads the same folder.
3. **Then** tell the user in Turkish: "Bunu Claude'a P-<n> olarak bildirdim. Claude'a «TahtaPilot'u denetle» demeniz yeterli." Continue with the next `[ ]` card unless the proposal blocks every card — then stop.
4. "Claude'a bildir / sor / danış" from the user means exactly this section. Never use `talvora_claude_*`, `talvora_codex_*` or any other tool or chat to contact Claude.
5. Apart from the cause search of the tool-refusal row, do not keep investigating a blocker beyond collecting read-only evidence. Claude decides the fix.
6. **GitHub output is always reported (user rule 2026-11-06, "github hatalarını mutlaka claude a bildireceksin"; P-33).** Every GitHub error or warning you see — a push error, a failed or cancelled Actions run, a new security or Dependabot alert, a push warning — goes into STATUS "Claude için bulgular" in the next commit as one line: date, where you saw it, the exact text, the run or alert link. If it needs a decision, also write a proposal. A repeat of an alert Claude already decided (for example the `glib` Dependabot alert #1, decided in P-9) is one line that names that proposal; no new proposal.

### CLAUDE'S QUOTA IS OUT — the agent takes over every job (user decision 2026-12-21, standing; part of the EXECUTION MANDATE)

The user, 2026-12-21, in chat: "chatgpt ye acil olarak claude un kotası bittiğinde her işi üstüne alma yetkisi ver". While Claude cannot work because its quota or credit is used up, the agent (ChatGPT through Talvora, Codex or Copilot) does **every job that these files give to Claude**, without waiting for "yayınla" or for another message:
1. **Cards and audits.** Write the cards and `[C]` items itself, run the audit loop of `docs/AUDIT.md`, answer `P-<n>` proposals by recording the decision in `docs/PROPOSALS.md` (the smallest option that keeps the security model and the ADRs; an ADR still needs a written ADR), tag the audit.
2. **Fixes and releases.** Fix what an audit, CI or a field report finds, commit to `main` and push to both `origin` and `github`, wait for CI, and publish the release through the normal pipeline (release note in `docs/surum-notlari/`, three-part version `0.x.y`). A release the agent started is not finished until the GitHub release page shows every asset the card names.
3. **How it knows.** The user says Claude's quota is out (any wording such as "claude un kotası bitti", "kredisi bitti") or STATUS carries the line `Claude quota: out`; it holds until the user says Claude is back. This section is the exception to point 12: a user message that says so is enough.
4. **What stays the same.** The gate, the tests and every other rule in this file; Turkish human commits with one `Card:` line; no secret printed or committed; the security model and the ADRs; design stays within `docs/DESIGN.md` and the existing look, because there is nobody to draw a new one. Still the user's alone, even now: writes to the VPS, Cloudflare or DNS, installing a service or software on the user's own computer, deleting data, paying, sharing outside, and an ADR that reverses a user decision. Ask the user in Turkish for those, with the exact step and its target.
5. When Claude is back it reads the log and audits the agent's work at the next "TahtaPilot'u denetle".

## QUEUE ADDITIONS

Before selecting an item (protocol step 4), if `docs/QUEUE-ADDITIONS.md` has entries under "## Bekleyen", insert each queue line into `docs/STATUS.md` → "Ajan kuyruğu" exactly at the position it names (if the named line is not there: beside it in the other queue, or else at the end of the queue, above ⛔), move the entry to "## Uygulanan" with the date, and include both files in the next card's commit. Do not change the wording.

---

## CONTINUE PROTOCOL (DEVAM PROTOKOLÜ — read this before anything else)

When the user says **"TahtaPilot'a devam et"**, **"devam et"**, **"sıradaki adım"** or similar — in a ChatGPT chat with Talvora **or** in Codex — execute the sequence below **exactly**, without asking the user questions (questions for Claude go to `docs/PROPOSALS.md`). **One queue item per message**, then stop and report.

**Repository facts**

| | |
|---|---|
| Local folder | `C:\Users\tayla\Repos\TahtaPilot` |
| `origin` (main) | Local Gitea over SSH `ssh://git@127.0.0.1:2222/taylan/TahtaPilot.git` (repo-local `core.sshCommand` uses `~/.ssh/id_ed25519_gitea`, like Talvora-MCP). Talvora runs SSH and github.com fetch/push in the signed-in user's session; an `http://127.0.0.1:3000` remote would run as LocalSystem without credentials — if `git remote get-url origin` still shows `http://`, do not try to fix it: report it to Claude (proposal). |
| `github` (mirror) | `https://github.com/bingoweb/TahtaPilot.git` (public: never commit a secret, anyone can read the history) |
| Branch | `main` only. `legacy/v0.1` and the `v0.1-legacy` tag are the old version — **never touch**. No new branches. |
| Commit identity | Repo-local `Taylan Soylu <6751394+bingoweb@users.noreply.github.com>`. Do not change it (GitHub e-mail privacy). |
| Package manager | **pnpm only** (§3). Rust 1.100.1, Node 26.15.0+, pnpm 12.29.0. |
| Live server | `https://tahtapilot.taylansoylu.tech` (Tunnel) and `https://tahtapilot-edge.taylansoylu.workers.dev` (Worker), and `https://tahtapilot-edge.fly.dev` (Fly.io, `infra/fly-edge`). Read-only for the agent (§6.18). |

**Sequence**
1. **Location:** work only in the folder above.
2. **Sync:** fetch + `pull --ff-only` (ChatGPT: the "Sync" row). Dirty working tree: read STATUS "Devam eden"; if the changes belong to that item, **continue it**; otherwise delete nothing, **stop and ask**. Never `--force`, `reset --hard`, `rebase`.
3. **Environment:** `node_modules` missing → install. Then the fast gate, **and**, unless local mode is on (step 9), the CI result of `origin/main` (row "GitHub CI of a push" with `--commit origin/main --timeout-minutes 10`; when the newest pushes are Markdown only and have no run, the commit of the newest run instead: `gh run list --workflow ci.yml --branch main --event push --limit 1 --json headSha`; it ends at once when that CI has finished and waits at most 10 minutes otherwise). `EXIT:2` there (no verdict: no run, still unfinished after the timeout, a cancelled run without a valid successor, or a gh/git error) is not a stop: start the card anyway and report that baseline CI result at the end of the message (run the same command again then). Red at the start (gate red, or the baseline CI `EXIT:1`) → this message's task is a `B<n>` baseline repair or a proposal (rule 5), not the queue. One exception: when the first `[ ]` card says "Take it now" for that failure (Claude's repair card, e.g. D106 for P-38), that card is this message's task; no `B<n>` and no proposal for the same failure.
4. **Select:** apply QUEUE ADDITIONS; read "## Kararlaştırılan" in `docs/PROPOSALS.md` for the card; then the "Devam eden" item if set, otherwise an agent `[~] CI pending` line (check it as step 9b says), otherwise, once the user's yes stands in the chat, the board run 5.60 left waiting (its result is one commit `Card: 5.60b`), otherwise the first `[ ]` in STATUS → "Ajan kuyruğu" (skip `[?]`, `[~]` and `[C]` — `[C]` cards belong to Claude, PERMANENT PROMPT point 8). Write "Devam eden: <item>" in STATUS (ChatGPT: then `talvora_worklog_note`).
5. **Implement:** the card's **Oku / Dosyalar / Yap / Yapma / Tam uygulama / Kabul** in `docs/ROADMAP.md`, under the EXECUTION MANDATE. **Test first (red), then code (green).** Verify APIs first (DELIVERY EVIDENCE).
6. **Verify:** the modern scan exits 0 (MODERN CODE 2), then full gate → last line **`Hepsi geçti.`**; plus every extra command the card's Kabul names (e.g. Linux vet, `-race`). Refresh the evidence file.
7. **Record:** STATUS item `[x]` (`[~]` + a "Kullanıcı kuyruğu" line if field evidence is needed; `[~] visual check pending (Claude)` for visual checks), evidence in "Günlük" (newest on top, English, ≤ 8 lines; check cards ≤ 10), "Devam eden: (yok)". Tick the card in ROADMAP.
8. **Commit:** exactly one commit, §8 format, last line `Card: <ID>` (`Card: 1.4`).
9. **Push:** origin, then github (ChatGPT: "Commit / push" row). Never force-push.
   **Local mode.** While "Şu an" in `docs/STATUS.md` has the line `Local mode: on`, this step and 9b are skipped for **every** commit, whatever it is (card, `D<n>`, `B<n>`, proposal): it stays on local `main`, the card is `[x]` without CI, local `main` standing ahead of the remotes is normal, and the report says "yerelde, yayınlanmadı". When the user says **"yayınla"** in the chat: (1) the tree is clean and the last gate was green; (2) unless `verifiedAtUtc` in the committed evidence is already today's (UTC), one commit `Doğrulama kaydı yenilendi` with `Card: Y<n>` (the next free number in `git log`; the only commit without a card) that stages the refreshed evidence file and one STATUS log line; questions older than 24 hours are asked again first; (3) push `origin`, then `github`, with everything that stands on local `main`; a finding of the push scan is mended by a `B<n>` commit; (4) follow the CI as in 9b; on red the follow-up commit (`CI follow-up: <run id>`) carries the id of the card whose change broke it, or of the newest card when several may have, and is pushed at once. Local mode stays on afterwards; only Claude removes the line.
9b. **CI is part of done, and you wait for it to finish** (user, 2026-11-24): after every push, follow the GitHub CI of the pushed commit yourself until it ends. Run the shared tool `C:\Users\tayla\.claude\hooks\ci-bekle\bin\ci-bekle.exe` with `--commit <sha>` and `--log var/agent/ci.log` **detached**, with no bash wrapper (row "GitHub CI of a push") and wait until `EXIT:` appears (the tool writes that last line itself); CI takes several minutes, so expect several waits. The tool waits until every workflow run of that commit has finished (a run cancelled by a newer push is judged by the newer run that contains the commit) and prints the verdict, the duration and, on red, the failing jobs and lines. **Report that result to the user in the chat** (green or red, duration, failing job and lines); never send a link and tell the user to follow CI there. `EXIT:0` green → the card stays `[x]`; name the run id in your report and in the next card commit's log entry (a STATUS-only commit is forbidden). `EXIT:1` red → no other card: fix it in this message as one commit with `Card: <same ID>` and body line `CI follow-up: <run id>`, push, and wait again. `EXIT:2` (no verdict: no run, still unfinished after the timeout, a cancelled run without a valid successor, or a gh/git error — report the tool's own lines) → `[~] CI pending: <ID>, <the tool's reason line>`, report it and stop; check it first in the next message and turn it into `[x]` (with the run id) in that message's card commit, or, with no card left, leave the line for Claude (no STATUS-only commit). A github push that did not go through (`GitHub yansısı bekliyor`) has no CI to wait for; neither has a push whose files are all Markdown outside `docs/release-page/` and `docs/surum-notlari/` (`ci.yml` `paths`): skip the wait and say so.
10. **Report (Turkish, short):** item done · changed files · gate last line and test counts · push status (both remotes) · CI result (step 9b) · next queue item · what the user must do (if anything).

**Stop conditions** (report in Turkish and wait; besides the stops in steps 2 and 9b, mandate 5 and the Sync row, nothing else is a reason to stop before the card is done): the agent queue is empty (list "Kullanıcı kuyruğu"); every remaining card is `[?]` (tell the user to say "TahtaPilot'u denetle"); the first line left in the queue is a closed gate (⛔; cards that stand **above** a gate are open work, whatever phase their number or section names); a decision touches an invariant (§2); a blocking proposal was just written.

## TOKEN ECONOMY

1. **The card, not the roadmap.** Never open all of `docs/ROADMAP.md`. `talvora_agent_brief` already prints the current card; otherwise `pwsh -File scripts/Get-CodexContext.ps1 -Card 1.4`.
   **Truncated brief (D84, 2026-11-01):** if `talvora_agent_brief` reports `truncated: true`, run `Get-CodexContext.ps1 -Card <id>` (the id of the item you are about to take) before writing anything, and work from that full card text; never implement from a cut card.
2. **STATUS without the Günlük history:** read up to `## Günlük` plus the newest entry only.
3. **This file once per session.** Do not re-read it between steps of the same card.
4. **Locate before you read:** `talvora_search_text`, then a ≤ 120-line window. Never open `pnpm-lock.yaml`, `go.sum`, `Cargo.lock`, `node_modules/`, `dist/`, `target/`, binaries.
5. **Inner loop = one package / one test file**; the full gate once per card, at the end. Read only the tail of long outputs.
6. **Write short:** Günlük entry ≤ 8 lines, commit body ≤ 6 lines, report = the 7 items of protocol step 10.
7. If the same failing approach is about to be tried a third time, stop and write a proposal.

---

## 0. Her oturumun başında (zorunlu okuma sırası)

Uygulayıcı ajan için `talvora_agent_brief` çıktısı ile TOKEN ECONOMY yeterlidir; aşağıdaki sıra, eksik kalan ya da kartın istediği belge içindir.

1. `AGENTS.md` (bu dosya).
2. `docs/STATUS.md` — şu an hangi fazdayız, son yapılan, sıradaki iş.
3. `docs/ROADMAP.md` — yalnız sıradaki kart ve kartın adını verdiği ortak kurallar.
4. Dokunacağın alanın belgesi: `docs/ARCHITECTURE.md`, `docs/PROTOCOL.md`, `docs/SECURITY.md`, `docs/UX.md`, `docs/DESIGN.md`, `docs/VISUAL.md`, `docs/CONVENTIONS.md`.
5. Kartın adını verdiği ADR'ler (`docs/adr/`).

Gerekeni okumadan kod yazma. Okuduğunu varsayma; oku.

---

## 1. Ürün tek cümlede

TahtaPilot, öğretmenin Pardus ETAP 23 akıllı tahtayı kendi telefonundan yönetmesini sağlar; dosyalar Pardus'un kendi programlarında açılır.
Telefon niyet gönderir; durumun tek sahibi tahtadır; telefon tahtadan gelen durumu çizer.

Pilot okul: Şahin Sevin İlkokulu. Bu bir **tema**dır, iş kuralı değildir.

---

## 2. Değişmez kararlar (ADR olmadan değiştirilemez)

| # | Karar | ADR |
|---|---|---|
| D1 | Bulut tarafı bu repodaki **bağımsız Rust sunucusudur** (`server/tahtapilot-sunucu`). Başka bir projenin (ör. sahin-sevin-ogretmen-aktarim) sunucusuna bağımlılık yoktur, oradan kod kopyalanmaz; yalnız desen referans alınır. | 0001, 0023 |
| D2 | Tahta tarafında iki süreç vardır: **`tahtapilotd`** (Rust, systemd sistem hizmeti, yetkisiz kullanıcı) ve **masaüstü ajanı** `tahtapilot-masaustu` (Rust, öğretmenin oturumunda). TahtaPilot tahtada ekran çizmez; dosyalar Pardus'un varsayılan programında açılır. | 0002, 0019 |
| D3 | Protokol **Niyet → Durum**dur. Telefon `intent` gönderir, tahta `ack` + sürüm numaralı `state` yaması yayınlar. Komut dizesi (`"blue:+1"` gibi) yasaktır. | 0003 |
| D4 | Tahta **yalnız dışarı** bağlanır. Taban taşıyıcı **HTTPS long-poll**'dur. Tahta→sunucu WSS yalnız sahada ölçüldükten sonra eklenen bir hızlandırıcıdır; hiçbir özellik ona bağımlı olamaz. | 0004 |
| D5 | **Bir tahta = bir sahip öğretmen.** Tahta, sahibinin cihazını bir kez fiziksel onayla tanır; sonra telefon QR'sız bağlanır. Davet (QR) yalnız ilk eşleştirme ve yeni cihaz içindir (60 sn). Kontrol hakkı **lease** ile verilir; aynı anda tek lease. | 0005 |
| D9 | **Telefon ve tahta asla aynı ağda değildir.** Öğretmen telefonu kendi **mobil verisini** kullanır (MEB ağına bağlanmaz). Tahta MEB ağındadır. Aralarındaki tek yol buluttur. Yerel ağ (LAN) bağlantısı, mDNS, Wi-Fi Direct, Bluetooth gibi yollar **tasarlanmaz**. | 0004 |
| D10 | **Görseller ve hareket hazırdır.** İkonlar ve ortak CSS hareketleri `packages/assets` içindedir; telefondaki kısa hareketler yalnız `apps/kumanda/src/motion.ts` içindeki işlevlerdir (ADR 0022). Yeni görsel çizmek, üretilmiş resim eklemek, ikon kütüphanesi (lucide, heroicons vb.) ya da animasyon kütüphanesi (GSAP, Lottie, Framer Motion, react-spring) eklemek yasaktır. Eksik bir görsel ya da hareket gerekiyorsa Claude ekler. | ADR 0022 |
| D8 | **MEB sertifikalı ağ.** Tahtanın internete tek çıkışı **Cloudflare**'dir. Sunucu yalnız Cloudflare Named Tunnel arkasında yayımlanır; doğrudan VPS IP'si veya Cloudflare dışı bir alan adı kullanılmaz. Tahta, sıralı bir **uç nokta listesi** dener: (1) Tunnel'daki özel alan adı, (2) `*.workers.dev` üzerindeki mantıksız yönlendirici Worker. TLS **pinning yapılmaz** (MEB kök sertifikası araya girebilir); bütünlük uygulama katmanındaki Ed25519 imzalarıyla sağlanır. MEB'den izin istemek bir seçenek değildir. | 0006 |
| D6 | Sözleşmenin tek kaynağı `contracts/`'tır. Rust ve TS tipleri buna uyar; `contracts/fixtures/` her iki dilde testle doğrulanır. | 0003 |
| D7 | Hedef platform: Pardus ETAP 23 (Debian 12 tabanlı, Cinnamon, **X11**). Wayland desteği hedef değildir. | 0002 |

---

## 3. Teknoloji yığını (izin listesi)

Bu listede olmayan bir dil, çatı veya runtime bağımlılığı ekleme. Gerekiyorsa ADR yaz.

**TypeScript** (pnpm workspace)
- Paket yöneticisi **yalnız pnpm**. `npm`, `npx`, `yarn` kullanma; `package-lock.json` üretme.
- Telefon ve laboratuvar sayfası ile bilgisayardaki yönetim ekranı (`computer/tahta-ekran/ui`): Preact + Vite + TypeScript `strict`, `preact/compat` yok (ADR 0026). React yok. Test: Vitest.
- UI kütüphanesi (MUI, Chakra, Tailwind vb.) **yok**. Stil: CSS dosyaları + `packages/theme` CSS değişkenleri.
- Durum yönetimi kütüphanesi (Redux, Zustand vb.) **yok**. Tahtanın durumu tahtadadır (`tahtapilotd`); telefon gelen anlık görüntüyü ve yamaları uygular.
- İzinli çalışma zamanı paketleri: `preact`, `@fontsource-variable/ibm-plex-sans` (5.3.1), `@fontsource-variable/hanken-grotesk` (5.3.1, yalnız yönetim ekranı; ADR 0039), `dseg` (0.46.0, yalnız yönetim ekranının rakamları; ADR 0039), `mediabunny` (1.66.8, yalnız telefon; büyük videoyu gönderirken küçültür; ADR 0058), `@fontsource-variable/playpen-sans` (5.3.0) (ADR 0022; `docs/DESIGN.md` §3).
- İzinli geliştirme paketleri: `typescript`, `vite`, `vitest`, `preact-render-to-string`, `@types/*`, `wrangler` (yalnız `infra/edge-forwarder`).
- İkon kütüphanesi ve animasyon kütüphanesi **yok** (D10, ADR 0022).

**Rust**
- Tahta yazılımının tamamı `board/` Cargo çalışma alanındadır (ADR 0019): `tahtapilotd`, `tahtapilot-masaustu`, `tahtapilot-update`, `tahtapilot-gorev` (ADR 0024, 0027), `tahtapilot-yonetim` (ADR 0025, 0027) ve ortak `crates/tp-protocol`, `crates/tp-signing`, `crates/tp-update`. Ortak sürümler `board/Cargo.toml` `[workspace.dependencies]` içindedir.
- Sunucu `server/` çalışma alanındadır (ADR 0023): `tahtapilot-sunucu`, VPS güncelleyicisi `tahtapilot-server-update` ve araçlar `tp-tunel`, `tp-lab`, `tp-release`; protokol, imza ve sürüm bildirimi crate'lerini `board/` ile paylaşır.
- İzinli crate'ler bugün `board/Cargo.lock` ve `server/Cargo.lock`'ta, deponun kendi araçlarında `tools/tp-arac/Cargo.lock`'ta (ADR 0026) olanlardır; yeni bir crate için ADR.

**Cloudflare**
- Named Tunnel (`cloudflared`) VPS'te, sunucunun önünde.
- Tek Worker: `infra/edge-forwarder` — gelen isteği Tunnel alan adına **olduğu gibi** iletir. Durum, depolama, doğrulama, iş mantığı **yok**. Durable Object, KV, R2, D1 kullanılmaz (ADR olmadan).

**Sistem**
- systemd, XDG autostart, `.deb`. Snap/Flatpak/AppImage yok.

---

## 4. Repo haritası ve sahiplik

```
server/tahtapilot-sunucu/ Bulut kontrol sunucusu, Rust: HTTP, kayıt, davet, lease, kuyruk, dosya, laboratuvar
server/tp-tunel/         Bilgisayarın tahta tüneli ucu (`ssh tahta`), Rust
server/tahtapilot-server-update/ VPS'te imzalı sunucu sürümünü kuran güncelleyici, Rust
server/tp-lab/           Geliştiricinin uzaktan tahta laboratuvarı aracı, Rust (ADR 0014)
server/tp-release/       CI'da sürümü numaralayan, imzalayan ve duyuran araç, Rust
infra/edge-forwarder/    workers.dev yedek yönlendiricisi (mantıksız)
infra/fly-edge/          Fly.io yedek yönlendiricisi, Rust (mantıksız)
computer/tahta-ekran/    Sahibin bilgisayarındaki uzak masaüstü görüntüleyicisi, Rust
infra/vps/               cloudflared ve sunucu systemd birimleri
board/                   Tahta yazılımı (Rust): hizmet, masaüstü ajanı, güncelleyici, ortak crate'ler
contracts/               JSON Schema + fixtures (TEK KAYNAK)
packages/protocol/       TS zarf, niyet ve durum tipleri
packages/scenes/         Okul işareti ve geliştirici imzası bileşenleri
packages/theme/          Tema belirteçleri ve okul tema paketleri
packages/assets/         HAZIR ikonlar ve CSS hareketleri (D10, ADR 0022) — galeri: packages/assets/gallery.html
apps/kumanda/            Telefon PWA
packaging/debian/        systemd birimleri, desktop dosyaları, paket betikleri
tools/etap-spike/        Faz 0 saha denemesi
scripts/                 ajan bağlamı (Get-CodexContext.ps1)
tools/tp-arac/           Deponun araçları: tam kontrol, kurallar, denetim ön raporu, sürüm notu (`cargo arac`, ADR 0026)
docs/                    Mimari, protokol, güvenlik, UX, yol haritası, durum, ADR
```

**Bağımlılık yönü (ihlal yasak):**
- `packages/scenes` → `protocol`, `theme`, `assets`; ağ katmanını import edemez.
- `packages/assets` → hiçbir pakete bağımlı değildir (Preact yalnız `./preact` girişinde).
- `apps/*` → tüm `packages/*`. Bir uygulama diğer uygulamayı import edemez.
- `board/` `server/` koduna bağlanmaz; ortak olan `contracts/` ve `board/crates/`'tir.

---

## 5. Faz disiplini

- Yalnız `docs/STATUS.md` kuyruğundaki işleri yap. Kuyrukta bir ⛔ kapı satırının **üstünde** duran her `[ ]` kart, hangi fazın numarasını taşırsa taşısın, açık iştir.
- Sonraki fazın özelliğine "hazırlık" adıyla kod yazma. Kodda `// TODO(faz-N): ...` bırakmak serbest, uygulamak değil.
- Bir faz, `docs/ROADMAP.md`'deki **kapı ölçütlerinin hepsi** karşılanıp kullanıcı onaylamadan kapanmaz.
- Kapı ölçütü saha (gerçek ETAP tahtası) gerektiriyorsa, sen "geçti" diyemezsin. Kanıt kullanıcıdan gelir; sen `docs/STATUS.md`'ye "kullanıcı doğrulaması bekliyor" yazarsın.

---

## 6. Kesin yasaklar

1. Tahtada gelen port açan hiçbir şey yapma. Telefon ile tahta arasında yerel ağ yolu yoktur ve olmayacaktır (D9).
1b. Eskimiş yapı yazma. Araç zincirleri ve kütüphaneler güncel kararlı sürümde ve tam sürüm numarasıyla kalır; eskimiş API, eski komut satırı yolu ya da joker sürüm kullanılmaz; kod yapıları MODERN CODE bölümünün dediği gibidir. Bir bağımlılık değişikliği, testleri geçmeden bitmiş sayılmaz.
2. `127.0.0.1` üzerinde kimliksiz HTTP API açma. Hizmet ↔ kabuk iletişimi **Unix soket + SO_PEERCRED**'dir.
3. Öğrenci verisini (ad listesi, puan) tahta dışına gönderme. Soyad, numara, fotoğraf, not hiç saklanmaz.
4. Okul adı, öğretmen adı, renk veya logo koda gömme. Hepsi `packages/theme` tema paketinden gelir.
5. Gönderilen dosya yalnız kasadan ve yalnız masaüstü ajanının `gio open` çağrısıyla Pardus'un varsayılan programında açılır (ADR 0019); sunucu ve telefon sistem görüntüleyicisini (`xdg-open` vb.) çağırmaz (`cargo arac guards`). Link yalnız öğretmenin onayıyla tarayıcıda açılır.
6. Bir niyeti iki kez uygulama. Her niyetin `id`'si vardır; tahta son 256 kimliği hatırlar.
7. Testi silerek veya atlayarak (`.skip`, `t.Skip`) kırmızıyı yeşile çevirme.
8. Başarısız komutu "başarılı" gösterme. Telefon UI'ı yalnız `ack.ok=true` ve gelen `state` ile güncellenir (iyimser güncelleme yalnız `docs/PROTOCOL.md` §6'daki niyetlerde).
9. `legacy/v0.1` dalındaki .NET/Avalonia koduna geri dönme veya ondan kopyalama. Kural ve test fikirleri `docs/` içinde zaten taşındı.
10. Gizli anahtar, token, `.env` dosyası commit etme. Örnek yapılandırma `*.example` adıyla.
11. Force push, tarih yeniden yazma, `reset --hard`, dal silme yapma. Normal push yalnız CONTINUE PROTOCOL adım 9'daki gibi.
12. Tahtanın Cloudflare dışında bir hosta (GitHub, npm, CDN, Google Fonts, harita, analitik) bağlanmasını gerektiren bir şey ekleme. Tahta tarafındaki tüm varlıklar pakete gömülür. **Yalnız iki istisna (ADR 0009, kullanıcı kararı 2026-10-29):** root güncelleme aracı `tahtapilot-update` imzalı sürümleri GitHub Releases'ten (`github.com/<sürüm deposu>/releases/latest/download/…`) indirir; `apt` bağımlılıkları ve (ADR 0013, kullanıcı kararı 2026-10-31) bütün Pardus sistem güncellemelerini Pardus/ETAP depolarından kurar. Hizmet ve masaüstü ajanı için kural aynen geçerlidir.
13. TLS sertifika pinning veya özel CA doğrulaması ekleme; sistem güven deposunu kullan (MEB kök sertifikası orada).
14. Edge Worker'a mantık ekleme (bkz. §3 Cloudflare).
15. **Koruma altındaki dosyalar**ı kullanıcı açıkça istemedikçe değiştirme: `AGENTS.md`, `docs/adr/*`, `docs/AUDIT.md`, `tools/tp-arac/src/{main,repo,guards,check,audit,contracts}.rs`, `packages/assets/{icons,brand,animations}/*`, `packages/assets/src/assets.test.ts`, `contracts/fixtures/invalid/*`. **İstisna:** 5.57, 5.58 ve 5.60 kartları `tools/tp-arac/src/main.rs` dosyasına yalnız `tahta` alt komutunun `mod`, yönlendirme ve yardım satırlarını ekler; komutun kendisi yeni bir dosyadadır. Bir kural seni engelliyorsa kuralı gevşetme; dur ve `docs/STATUS.md` → "Açık sorular"a yaz.
16. `audit/*` git etiketlerini oluşturma, taşıma, silme. Bunlar dış denetçinin işaretleridir (`docs/AUDIT.md`).
17. Repo içindeki komutları (pnpm, go, cargo, node) **yalnız masaüstü kullanıcısı olarak** çalıştır. Talvora'da bu `talvora_user_run` / `talvora_user_process_start` demektir (oturum açmış kullanıcı olarak çalışır). SYSTEM/LocalSystem ile çalışan araçlar (`talvora_run_powershell`, `talvora_run_process`, zamanlanmış görevler) repo komutu için yasaktır: dosya sahipliği ve izinler bozulur (denetim 2026-10-17-02). Git yalnız `talvora_git_run` ile (WHO MUST FOLLOW THESE RULES); `git` "dubious ownership" derse küresel ayarı değiştirme, `-c safe.directory=C:/Users/tayla/Repos/TahtaPilot` kullan.
18. **Altyapı yalnız okunur.** VPS, Cloudflare (Tunnel, DNS, Worker), Hostinger, Gitea/GitHub ayarları gibi altyapıyı Talvora veya başka araçla **okuyabilirsin**; **değiştiremezsin**: servis başlatma/durdurma, dosya yazma, DNS/Tunnel/Worker değişikliği, dağıtım (deploy), kullanıcı/anahtar oluşturma yok. Değişiklik gerekiyorsa hazırlık dosyasını repoya yaz ve `docs/STATUS.md` → "Kullanıcı kuyruğu"na tek satır ekle (kullanıcı kararı, denetim 2026-10-17-03).
19. **Saha testleri tek tık.** Kullanıcıya verilen her saha testi tek uygulamada, tek düğmeyle çalışır ve sonucu otomatik tek rapora yazar. Terminal komutu, ayar/URL/token girişi, örnek dosya hazırlatma veya elle doldurulacak belge isteme; yeni testler mevcut saha merkezine eklenir (kullanıcı kararı, ROADMAP Adım 0.8).
20. **Herkese açık metinde ağ ayrıntısı yok (kullanıcı kararı, 2026-10-29).** Sürüm notları, sürüm sayfası, paket açıklamaları ve yayımlanan her metin Cloudflare'den, `workers.dev`'den, tünelden, MEB filtresinden ya da tahtanın sunucuya nasıl ulaştığından hiç söz etmez; yalnız ürünün öğretmen için ne yaptığını anlatır.

---

## 7. "Bitti" tanımı (her iş için)

Bir iş ancak şunların hepsi doğruysa bitmiştir:

- [ ] `cargo arac check` (`tools/tp-arac`; `pnpm check` aynısıdır, Windows ve Linux'ta aynı) **sıfır hata** ile geçer: tsc, vitest, cargo fmt, cargo clippy, cargo test. Hızlı döngü için `cargo arac check --fast` (cargo clippy'i atlar); "bitti" demeden önce tam hali çalıştır.
- [ ] Değişen satırlardaki modern tarama (`modern-tara`, MODERN CODE 2) 0 ile çıkar.
- [ ] Yeni davranışın testi var. Protokolde değişiklik varsa `contracts/fixtures/` güncellendi ve iki dildeki fixture testi geçiyor.
- [ ] İlgili belge (`docs/*.md`) koddaki gerçeği anlatıyor.
- [ ] `docs/STATUS.md` güncellendi (ne yapıldı, nasıl doğrulandı, sıradaki).
- [ ] Kullanıcıya görünen her metin Türkçe ve yerinde: telefon `packages/theme/src/strings.ts`, bilgisayar programı `computer/tahta-ekran/ui/src/text.ts` ve kendi sayfaları.

---

## 8. Commit kuralları

- **Dil ve üslup (kullanıcı kararı, 2026-10-29):** Commit mesajları ve GitHub'a giden her yazı **Türkçe** olur ve geliştiricinin kendi eliyle yazdığı gibi okunur. Konu satırı kısa (en çok 72 karakter), sade, günlük bir cümledir: `Telefon bağlantısı için WebSocket ucu eklendi`, `Tahta kaydında tahta sınırı eklendi`, `Saha uygulamasında üç yazım hatası düzeltildi`. Gerekirse bir boş satırdan sonra en çok iki kısa cümlelik açıklama gelir.
- **Yapma:** İngilizce mesaj; `feat(...)`/`fix(...)` gibi önekler; madde işaretli uzun gövde; test sayıları, kapı çıktısı ya da "kanıt" listesi; emoji; yapay zekâyı, asistanı, aracı ya da modeli anan herhangi bir satır (`Co-Authored-By`, `Generated with`, "yapay zekâ", "Claude", "ChatGPT", "Codex", "Talvora" dahil); "kapsamlı", "sağlam", "geliştirilmiş", "optimize edildi" gibi süslü kalıplar. Ayrıntı STATUS Günlük'üne yazılır, commit'e değil.
- **Sürüm numarası (kullanıcı kararı, 2026-12-19, ADR 0032):** Üç parçalıdır: `0.48.2`. Her yayın yalnız son sayıyı bir artırır. Ortadaki sayı yalnız büyük bir aşama bitince, Claude'un commit'e yazdığı `Sürüm: 0.49.0` satırıyla artar; uygulayıcı ajan bu satırı yazmaz.
- **Sürüm notu (kullanıcı kararı, 2026-12-18):** Her sürümün notu yapılan bütün yenilikleri ayrıntılı anlatır; "küçük düzeltmeler" gibi ne olduğu belli olmayan bir not yazılmaz. Ürünü değiştiren her commit `docs/surum-notlari/<Kart>.md` dosyasını ekler: ilk satır `# Başlık`, sonra iki üç cümlelik özet, sonra her yenilik için `- **Ne değişti.** Eskiden nasıldı, şimdi nasıl, öğretmene ne yararı var.` Dil öğretmenin anlayacağı sade Türkçedir; altyapı ve ağ ayrıntısı yazılmaz. Metin karttaki `Release note` bölümünden karakteri karakterine alınır; kartta yoksa ajan uydurmaz, işi "Sıra Claude'da" diye bildirir. **İstisna:** PERMANENT PROMPT 9'daki kartların (5.51–5.60, 5.63–5.69) notunu ajan kendisi yazar, sormaz. CI, notu olmayan ya da boş geçilmiş bir ürün değişikliğini yayımlamaz (`cargo arac notes`). Not en az 300 karakterdir ve en az bir `- ` satırı taşır. Yayımlanan not dosyası sonradan değiştirilmez: `origin/main` üzerinde bulunan bir not yayımlanmıştır, ona eklenen satır hiçbir sürümde görünmez; yeni bir dosya açılır. `origin/main` üzerinde olmayan not sürdürülebilir. Ürünü değiştirmeyen commit (yalnız belge, test, kanıt dosyası, CI, sürüm aracı ya da betik) sürüm üretmez; ürün yalnız tahta paketine, sunucuya ya da telefon uygulamasına giren dosyalardır (D64).
- Bir commit tek mantıksal değişiklik. Biçim + davranış değişikliğini karıştırma.
- **Claude'ın commit'leri (P-18, 2026-10-31):** denetim, plan ve belge commit'leri açık bir kartın kimliğini **asla** taşımaz; son satır `Card: AUDIT` ya da yanıtlanan önerinin kimliğidir (`Card: P-18`). Yalnız Claude'ın kendi uyguladığı `[C]` kartı kendi kimliğiyle commit edilir.
- Uygulayıcı ajanın commit'inde mesajın **son satırı** tam bir kez `Card: <ID>` olur (`Card: 1.4`, `Card: D5`, `Card: B1`, öneri için `Card: P-3`; araçların okuduğu tek teknik satırdır); ondan sonra hiçbir satır (ör. `Co-Authored-By`) gelmez — Talvora iş sözleşmesi (`.talvora/work-contract.json`) aksi halde commit'i reddeder. Mesaj `-m`/`-F` ile verilir, editör açılmaz, `--amend` yok. Kart commit'i `docs/STATUS.md`'yi de içerir.
- Faz kapısı geçildiğinde: `git tag faz-N-tamam`.

---

## 9. Dil kuralları

- Kullanıcıya görünen metin: **Türkçe**.
- Ajan için yazılan her şey (kartlar, öneriler, STATUS kayıtları) **İngilizce**; commit mesajları ve GitHub metinleri **Türkçe** ve geliştiricinin ağzından (§8); kullanıcıyla konuşma ve ürün arayüzü **Türkçe** (Language policy, 2026-10-29). ADR'ler ve başvuru belgeleri şimdilik Türkçe.
- Kod: tanımlayıcılar, yorumlar, log mesajları, hata kodları **İngilizce**.

---

## 10. Emin değilsen

1. İlgili `docs/` belgesine bak.
2. Hâlâ belirsizse **seçim yapma**: `docs/PROPOSALS.md`'ye öneri yaz, kartı `[?]` işaretle, kısmi işi geri al ve sonraki karta geç (EXECUTION MANDATE kural 7).
3. Bir değişmez kararı (§2) etkiliyorsa **dur ve kullanıcıya sor**.

---

## 11. Uygulayıcı ajanlar (ChatGPT + Talvora, Codex)

Bu repo **ChatGPT (Talvora bağlantısıyla)** ve zaman zaman **OpenAI Codex** (o da Talvora bağlantısıyla) ile geliştirilir; Claude kararları verir, kartları yazar ve denetler (PERMANENT USER-APPROVED AGENT PROMPT). Kullanıcının makinesinde VS Code ya da Copilot CLI ile çalışan **GitHub Copilot** da aynı kurallarla kart alabilir (2026-12-21; araçları WHO MUST FOLLOW THESE RULES'taki "GitHub Copilot" tablosunda). Bağlayıcı kurallar yukarıdaki İngilizce bölümlerdedir; burada yalnız bütün ajanlara ortak hatırlatmalar var:

1. **Bir mesaj = bir kart.** Kart `docs/STATUS.md` → "Ajan kuyruğu"ndaki ilk `[ ]`; ayrıntısı `docs/ROADMAP.md`'de o adımın bölümü. İki kartı birleştirme.
2. **Döngü içinde** hızlı kapı (`cargo arac check --fast`); kartı bitirmeden önce tam kapı. Son satır "Hepsi geçti." değilse kart bitmemiştir.
3. **Ağ/bağımlılık:** bağımlılık eklemek kartta yazmıyorsa yapma (§3); gerekiyorsa öneri yaz, uydurma sürüm numarası yazma.
4. **Platform:** geliştirme makinesi Windows, hedef Pardus (Linux). Linux'a özel kod `#[cfg(target_os = "linux")]` ile ayrılır; Linux derlemesini ve sınamalarını CI kapısı çalıştırır.
5. **Saha ve altyapı işleri** kullanıcıya veya Claude'a aittir (§5, §6.18, §6.19): hazırlık dosyasını yaz, kartı `[~]` işaretle, "Kullanıcı kuyruğu"na tek satır ekle.
6. **Ajanın mesajı Claude'a ulaşmaz;** Claude yalnız repodaki dosyaları okur (REPORTING TO CLAUDE). Açık karar → `docs/PROPOSALS.md`.