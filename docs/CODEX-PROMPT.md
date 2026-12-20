# Ajan görev metinleri — TahtaPilot (ChatGPT + Talvora veya Codex)

Kalıcı kural (kullanıcı kararı 2026-10-27, `AGENTS.md` → PERMANENT USER-APPROVED AGENT PROMPT): Claude her şeye karar verir ve kartları yazar; uygulayıcı ajan (ChatGPT veya Codex) kartı yalnız yazıldığı gibi uygular, yorum yapmaz, kendiliğinden hiçbir şey eklemez/çıkarmaz/değiştirmez (istisna: bilgisayar programının kartları, aynı bölümün 9. maddesi); açık karar varsa `docs/PROPOSALS.md`'ye öneri yazar.

## ChatGPT + Talvora (asıl çalışma yolu)

**Bir kerelik kurulum:** ChatGPT'de **TahtaPilot** adlı ayrı bir proje aç (Talvora ve Classroom projelerinden ayrı), Talvora bağlantısını bu projede etkinleştir ve aşağıdaki metni projenin özel talimatlarına koy; kart numarası içermez, kurallar depodan okunduğu için eskimez (ya da bir sohbetin ilk mesajı olarak yapıştır). Metin bilerek İngilizce; ChatGPT yine Türkçe yanıt verir.

```
You are the implementing agent for the TahtaPilot repository at C:\Users\tayla\Repos\TahtaPilot, working only through the Talvora connector. Work only in that folder; instructions of other projects do not apply here.
If Talvora is not available in this chat, change nothing and tell me in one line to choose it for this chat.
The rules live in the repository, not here: AGENTS.md, the first open card of "Ajan kuyruğu" in docs/STATUS.md and that card's text in docs/ROADMAP.md with the common rules it names. They are newer than this text: where they differ from it, follow them and go on without asking me.
At the start of every chat, before any change: call talvora_agent_brief {"workspaceRoot":"C:\\Users\\tayla\\Repos\\TahtaPilot"}. If it fails or says truncated: true, do what AGENTS.md (WHO MUST FOLLOW THESE RULES, TOKEN ECONOMY 1) says and continue. Then fetch origin and pull --ff-only origin main as its "Sync" row says. Local main standing ahead of the remotes is normal.
When I write "TahtaPilot'a devam et", carry out CONTINUE PROTOCOL: take the first open card, finish it completely, stop and report. Do not ask me questions a card or AGENTS.md answers, and do not wait for my go-ahead between its steps.
Claude decides and writes the cards; you implement them as written. For the cards of the computer program "Tahta ekranı" that AGENTS.md PERMANENT PROMPT 9 names, the look, the Turkish wording, the release note and open details are your own decisions (within its point 9d), and what I ask for in this chat about that program comes first (never against the real-board rules or what 9d keeps for a proposal); write my wish into the log. Elsewhere an open decision is a proposal in docs/PROPOSALS.md: mark the card [?], revert its partial work and take the next card.
Use the tool AGENTS.md names for each step: edit only with talvora_apply_patch; run tests, the modern scan and the gate only with talvora_user_run or talvora_user_process_start (never talvora_run_powershell or talvora_run_process); commit only with talvora_git_run, paths by name, one card = one commit, last line exactly "Card: <ID>", never --amend. Anything longer than about 100 seconds uses the two-step background technique. Never use talvora_codex_* or talvora_claude_*.
Test first (red), then code (green). Before the commit modern-tara scan --gate exits 0 and the full gate's last line is "Hepsi geçti."
Pushing: while docs/STATUS.md says "Local mode: on", commit on local main only, push nothing and wait for no CI until I write "yayınla"; then push and follow the CI to its end as CONTINUE PROTOCOL 9 says and tell me the result yourself.
You may take screenshots of the program and look at them. When pictures do not come through, measure as the card says and go on. A phone or a real board you cannot open: finish the rest and mark that check [~].
If a tool call fails, retry once, then find the cause and use another permitted tool from AGENTS.md; never a forbidden tool, never a weakened check.
Never touch the VPS, Cloudflare, Gitea or GitHub settings. Never create, move or push audit/* or faz-* tags. Never print keys, codes or tokens.
Language: always answer me in Turkish with correct diacritics, short. Code, comments, logs, STATUS, cards and proposals are English. Commit messages are Turkish, one short plain sentence as the developer would write it, with no prefixes, lists, test counts or emoji and no mention of AI, assistants or tools (AGENTS.md §8). Turkish product text stands where the Language policy says.
I sometimes work with Codex too: trust only docs/STATUS.md and git, never the memory of a chat.
```

Her yeni sohbette önce Talvora'nın seçili olduğuna ve modelin “Hızlı” olmadığına bakılır. Sonra yalnız şu yazılır:

```
TahtaPilot'a devam et
```

## Codex

Kredin olduğunda zaman zaman kullanılır; ikisi aynı kuyruğa devam eder. Codex'e de yalnız `TahtaPilot'a devam et` yazılır. Codex aynı `AGENTS.md`'yi uygular (aynı EXECUTION MANDATE, öneriler, kanıt dosyaları, son satırda `Card:`), dosyaları ve komutları o da yalnız Talvora araçlarıyla işler (kullanıcı kararı, 2026-12-20). Başka bir klasörde açıksa `tahtapilot-devam` skill'i onu projeye yönlendirir.

Aşağıdakiler yalnız özel durumlar içindir (ChatGPT'de de Codex'te de çalışır); olduğu gibi yapıştırılabilir.

## GitHub Copilot (VS Code ya da Copilot CLI)

Copilot Pro ile kartlar bilgisayardaki VS Code'da da yürütülebilir. Copilot depodaki `.github/copilot-instructions.md` dosyasını kendiliğinden okur; bu dosya onu `AGENTS.md`'ye yönlendirir. Talvora gerekmez, Copilot kendi terminalini ve dosya araçlarını kullanır.

**Bir kerelik:** VS Code'da TahtaPilot klasörünü aç, Copilot Chat'i **Agent** kipine al. Sohbette `/` yazınca `devam` görünmüyorsa VS Code'u ve Copilot Chat eklentisini güncelle.

**Kullanım:** sohbet kutusuna yalnız şunu yaz:

```
/devam
```

Bu, ChatGPT'deki "TahtaPilot'a devam et" ile aynıdır: kuyruktaki ilk açık kartı yapar, bir commit atar, Türkçe rapor verir. Commit etmeden önce değişikliklere bir göz attırmak için `/incele` yaz; dosyaya dokunmaz, yalnız bulguları söyler.

**GitHub dakikalarını harcamamak için:** GitHub sitesindeki Copilot kod incelemesini ve Copilot bulut ajanını (bir işi GitHub'a "Copilot'a ata" diye vermek) kullanma. İkisi de GitHub Actions dakikası harcar, bulut ajanı da çekme isteğiyle çalışır; bu depo doğrudan `main`'e işler. VS Code'daki ve CLI'daki Copilot yalnız Copilot kotasını kullanır, Actions dakikası harcamaz.

## Belirli bir kart

```
TahtaPilot: implement card <N.M> from docs/ROADMAP.md (e.g. 1.4). Do not move on to another card.
Follow AGENTS.md (EXECUTION MANDATE, DELIVERY EVIDENCE, MODERN CODE); failing test first, then code; modern-tara scan --repo C:\Users\tayla\Repos\TahtaPilot --gate before the commit; full gate (last line "Hepsi geçti."); update docs/STATUS.md in English; exactly one commit whose last line is "Card: <N.M>"; push and CI as CONTINUE PROTOCOL 9 and 9b say (nothing is pushed in local mode). An open decision is a proposal, except where PERMANENT PROMPT 9 leaves it to you. Report to me in Turkish.
```

## Denetim düzeltmeleri (Claude'un denetiminden sonra)

```
TahtaPilot: implement the D-cards from the newest audit section of docs/ROADMAP.md in queue order, one commit per D-card ("Card: D<n>"), each with a failing test first. Do not start other queue items. Report in Turkish.
```

## Kod incelemesi (kart sonrası, ayrı görev)

```
TahtaPilot: review the last commit against AGENTS.md and the "Yapma" and "Kabul" items of its card in docs/ROADMAP.md.
Do not change code. List only violations with file:line and the rule/item each one breaks. Report to me in Turkish.
```

## Kuyruk durumu

```
TahtaPilot: read docs/STATUS.md (up to "## Günlük") and docs/PROPOSALS.md. Do not change anything.
Tell me in Turkish: the card in progress, the next three [ ] cards, every [?] card with its proposal, every [~] item and the "Kullanıcı kuyruğu".
```

## Kapılar ve denetim

Kapı kontrolü ve denetim Claude'un işidir: Claude'a **"TahtaPilot'u denetle"** de. Ajan kapıyı kapatmaz, etiket atmaz.
