# GitHub Copilot — TahtaPilot

Every rule of this repository lives in `AGENTS.md`. This file adds no rule; it only tells Copilot where to look. Where the two ever differ, `AGENTS.md` wins.

- **Before any change:** read `AGENTS.md`, then the head of `docs/STATUS.md` and the first open card of "Ajan kuyruğu" with its text in `docs/ROADMAP.md`.
- **Tools:** you work in VS Code agent mode or the Copilot CLI on the user's machine, not through Talvora. Use the "GitHub Copilot" row group of `AGENTS.md` → WHO MUST FOLLOW THESE RULES for every step (sync, tests, gate, commit, push).
- **"TahtaPilot'a devam et" / "devam et":** run `AGENTS.md` → CONTINUE PROTOCOL, one card per message. The prompt file `/devam` does the same.
- **Language:** answer the user in Turkish; code, comments, logs, STATUS, cards and proposals in English; commit messages in Turkish as `AGENTS.md` §8 says, with no mention of AI, assistants or tools.

## When reviewing a change

Judge the diff against these parts of `AGENTS.md`, in this order, and name the section in every finding:

1. §2 invariants and §6 hard bans — any breach is a blocker.
2. §7 definition of done: test first, the full gate (`cargo arac check`, last line `Hepsi geçti.`), the `modern-tara` scan.
3. §8 commit rules: one logical change, Turkish subject, last line exactly `Card: <ID>`, a release note in `docs/surum-notlari/` for a product change.
4. Language policy and §9: Turkish product text only where the policy places it, with correct TDK spelling; English identifiers and comments.
5. MODERN CODE and TOOLCHAIN PREFERENCE: Rust/cargo, pnpm, uv; no new dependency a card does not name (§3).

Write the review in Turkish, short, most severe first; say plainly when nothing was found.
