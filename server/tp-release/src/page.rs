//! The public release page: the newest release and what the last ten brought,
//! put between the `AUTO` markers of docs/release-page/README.md.

use jiff::{Timestamp, civil::Date, tz::Offset};
use serde::Deserialize;
use tp_protocol::release;

const MONTHS: [&str; 12] = [
    "Ocak", "Şubat", "Mart", "Nisan", "Mayıs", "Haziran", "Temmuz", "Ağustos", "Eylül", "Ekim",
    "Kasım", "Aralık",
];
const TURKEY: Offset = Offset::constant(3);
const SHOWN: usize = 10;

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Release {
    tag_name: String,
    published_at: Timestamp,
    body: String,
}

impl Release {
    fn version(&self) -> &str {
        self.tag_name.strip_prefix('v').unwrap_or_default()
    }

    /// The titles of the notes and the way to all of them.
    fn summary(&self) -> Option<String> {
        let titles = self.body.lines().filter_map(|l| l.strip_prefix("### "));
        let titles = titles.collect::<Vec<_>>().join("; ");
        let tag = &self.tag_name;
        (!titles.is_empty()).then(|| format!("{titles} · [Ayrıntılar](../../releases/tag/{tag})"))
    }
}

/// The page for `latest`, published on `date` ("none" before any release).
pub fn render(template: &str, releases: &str, latest: &str, date: &str) -> Result<String, String> {
    let mut page = template.to_owned();
    if latest != "none" {
        if !release::is_release(latest) {
            return Err(format!("invalid latest release version {latest:?}"));
        }
        let date = date
            .parse::<Date>()
            .map_err(|e| format!("release date: {e}"))?;
        let newest = format!(
            r#"<p align="center"><b>Son sürüm: {latest} ({})</b> · {} · <a href="../../releases/download/v{latest}/tahtapilot_{latest}_amd64.deb">Tahta paketini indir</a></p>"#,
            release::codename(latest),
            in_turkish(date),
        );
        page = fill(&page, "LATEST", &newest)?;
    }
    if let Some(history) = history(releases)? {
        page = fill(&page, "HISTORY", &history)?;
    }
    Ok(page)
}

fn in_turkish(date: Date) -> String {
    let month = usize::try_from(date.month() - 1).map_or("", |m| MONTHS[m]);
    format!("{} {month} {}", date.day(), date.year())
}

fn fill(page: &str, section: &str, text: &str) -> Result<String, String> {
    let (open, close) = (
        format!("<!-- AUTO:{section} -->"),
        format!("<!-- /AUTO:{section} -->"),
    );
    page.split_once(&open)
        .and_then(|(before, rest)| {
            let (_, after) = rest.split_once(&close)?;
            Some(format!("{before}{open}\n{text}\n{close}{after}"))
        })
        .ok_or_else(|| format!("the page has no {section} markers"))
}

/// The table of the newest releases that told something.
fn history(releases: &str) -> Result<Option<String>, String> {
    let mut releases: Vec<Release> =
        serde_json::from_str(releases).map_err(|e| format!("published releases: {e}"))?;
    releases.retain(|r| release::is_release(r.version()));
    releases.sort_by(|a, b| release::compare(b.version(), a.version()));
    let told = releases.iter().filter_map(|r| Some((r, r.summary()?)));
    let mut table = vec!["| Sürüm | Tarih | Yenilikler |\n| --- | --- | --- |".to_owned()];
    table.extend(told.take(SHOWN).map(|(r, summary)| {
        let date = in_turkish(TURKEY.to_datetime(r.published_at).date());
        format!("| {} | {date} | {summary} |", r.version())
    }));
    Ok((table.len() > 1).then(|| table.join("\n")))
}

#[cfg(test)]
mod tests {
    use serde_json::{Value, json};

    use super::*;

    const PAGE: &str = "Before latest\n<!-- AUTO:LATEST -->\nOriginal latest.\n<!-- /AUTO:LATEST -->\n\
        <!-- AUTO:STATUS -->\nKeep the status.\n<!-- /AUTO:STATUS -->\n\
        <!-- AUTO:HISTORY -->\nOriginal history.\n<!-- /AUTO:HISTORY -->\nAfter history\r\n";

    fn published(tag: &str, at: &str, body: &str) -> Value {
        json!({ "tagName": tag, "publishedAt": at, "body": body })
    }

    /// The page with only its history filled.
    fn with_history(releases: &[Value]) -> String {
        let releases = serde_json::to_string(releases).unwrap();
        render(PAGE, &releases, "none", "2026-11-01").unwrap()
    }

    #[test]
    fn names_the_newest_release() {
        let got = render(PAGE, "[]", "0.023", "2026-11-02").unwrap();
        let want = r#"<p align="center"><b>Son sürüm: 0.023 (Melinda)</b> · 2 Kasım 2026 · <a href="../../releases/download/v0.023/tahtapilot_0.023_amd64.deb">Tahta paketini indir</a></p>"#;
        assert_eq!(got, PAGE.replace("Original latest.", want));
        assert_eq!(render(PAGE, "[]", "none", "").unwrap(), PAGE);
        assert!(render(PAGE, "[]", "0.23", "2026-11-02").is_err());
        assert!(render(PAGE, "[]", "0.023", "yesterday").is_err());
        assert!(render("No markers", "[]", "0.023", "2026-11-02").is_err());
    }

    #[test]
    fn tells_what_the_newest_ten_brought() {
        let noon = "2026-10-31T12:34:40Z";
        let mut releases: Vec<_> = (0..10)
            .map(|n| published(&format!("v0.9.{n}"), noon, &format!("### Change {n}")))
            .collect();
        // Already the next day in Turkey.
        releases.push(published("v0.9.10", "2026-10-31T22:30:00Z", "### Ten"));
        releases.push(published("v1.2", noon, "### Not a release number"));
        let rows: Vec<String> = with_history(&releases)
            .lines()
            .filter(|l| l.starts_with("| ") && l.ends_with(" |"))
            .map(str::to_owned)
            .collect();
        assert_eq!(rows.len(), 2 + 10);
        assert_eq!(rows[0], "| Sürüm | Tarih | Yenilikler |");
        assert!(rows[2].starts_with("| 0.9.10 | 1 Kasım 2026 | Ten · "));
        assert!(rows[3].starts_with("| 0.9.9 | 31 Ekim 2026 | Change 9 · "));
        assert!(rows[11].starts_with("| 0.9.1 | 31 Ekim 2026 | Change 1 · "));
    }

    #[test]
    fn leads_to_the_detailed_notes() {
        let body = "**Tahtaya kuracağın dosya:** `x.deb`\n\n## Bu sürümde\n\n### Yeni sunucu\n\nGiriş.\n\n- **Uzun.** Anlatım\n\n### İkinci iş\n\n- Bir\n\nKaynak: 1111111";
        let got = with_history(&[published("v0.370", "2026-12-18T08:00:00Z", body)]);
        let row = "| 0.370 | 18 Aralık 2026 | Yeni sunucu; İkinci iş · [Ayrıntılar](../../releases/tag/v0.370) |";
        assert!(got.contains(row), "{got}");
        assert!(!got.contains("kuracağın"), "{got}");
    }

    #[test]
    fn leaves_out_releases_that_told_nothing() {
        let at = "2026-11-01T08:00:00Z";
        let silent = published("v0.48.2", at, "Kaynak: 5");
        let told = published("v0.48.1", at, "### A real change\n\nKaynak: 1");
        assert_eq!(with_history(&[]), PAGE);
        assert_eq!(with_history(std::slice::from_ref(&silent)), PAGE);
        let table = "| Sürüm | Tarih | Yenilikler |\n| --- | --- | --- |\n\
            | 0.48.1 | 1 Kasım 2026 | A real change · [Ayrıntılar](../../releases/tag/v0.48.1) |";
        assert_eq!(
            with_history(&[silent, told]),
            PAGE.replace("Original history.", table)
        );
    }
}
