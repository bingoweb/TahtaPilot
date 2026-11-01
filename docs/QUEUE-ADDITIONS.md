# Kuyruk eklemeleri (Claude → ajan)

> Ajan `docs/STATUS.md` üzerinde çalışıyor olabilirken Claude yeni kartları buraya ekler. Ajan sıradaki öğeyi seçmeden önce bunları AGENTS.md → QUEUE ADDITIONS'a göre uygular: her kuyruk satırını belirtilen yere birebir ekler, girdiyi tarihiyle "Uygulanan"a taşır ve iki dosyayı sonraki kartın commit'ine katar. Satırların metni değiştirilmez.

## Bekleyen

- **2026-11-01 — P-25 answered.** Insert this line into "Ajan kuyruğu" directly before the `1.14` line:
  - `- [ ] **D76** — Back-to-back board requests no longer wait for the next second: sign-time serialization keyed by the exact signed content (P-25).`
  And append to the existing `1.14` line, after "End-to-end and load test.": ` Amended 2026-11-01 (P-25): after D76, two runs, healthy p95 < 300 ms, faulty p95 < 2000 ms.`
- **2026-11-01 — Effortless phone sending (user decision: no setup asked of the teacher, stay in the browser).** Insert these lines into "Ajan kuyruğu" in this order, directly after the `1.14` line and before the `Kapı 1` line:
  - `- [ ] **2.8** — Sending never asks the teacher to try again: automatic retries, screen kept awake, data question above 50 MiB.`
  - `- [ ] **2.9** — Several files in one go: picker and Android Paylaş take up to 10 files, sent in order, board ends on the first, phone moves between them.`
  - `- [ ] **2.10** — "Kopyaladığını gönder": a copied photo or link is sent with one touch (iPhone path).`
  - `- [C] **2.9v** — (Claude) Look of batch, retry and paste.`
  And this line into "Kullanıcı kuyruğu" at the top:
  - `- [~] **2.8–2.10 field** — On a physical Android phone and an iPhone: send a PDF while switching to WhatsApp and back (it must finish by itself), select 5 photos at once, copy a photo in WhatsApp (iPhone) and a link (both) and use "Kopyaladığını gönder"; confirm everything opens on the physical ETAP 23 board without any setting or question.`

## Uygulanan

(henüz yok)
