//! Builds packages/assets/gallery.html: a single offline file showing the
//! formal palette, every icon and the shared CSS motion (ADR 0022). Run it
//! after adding assets.

use std::{fs, path::Path};

use crate::{Done, Failure, repo};

const PAGE: &str = include_str!("gallery.html");
const INKS: [&str; 16] = [
    "page",
    "panel",
    "panel-head",
    "line",
    "line-strong",
    "ink",
    "ink-muted",
    "navy",
    "navy-dark",
    "navy-soft",
    "red",
    "red-soft",
    "green",
    "green-soft",
    "amber",
    "amber-soft",
];

fn page(root: &Path) -> Result<String, Failure> {
    let icon = |name: &str| repo::read(root, &format!("packages/assets/icons/{name}.svg"));
    let mut names = Vec::new();
    for entry in fs::read_dir(root.join("packages/assets/icons"))? {
        let name = entry?.file_name().to_string_lossy().into_owned();
        names.extend(name.ends_with(".svg").then_some(name));
    }
    // By the whole file name, then without its ending.
    names.sort_unstable();
    for name in &mut names {
        name.truncate(name.len() - ".svg".len());
    }
    let icons = names
        .iter()
        .map(|name| {
            let svg = icon(name)?;
            Ok(format!(
                r#"<figure class="g-icon"><div>{svg}</div><figcaption>{name}</figcaption></figure>"#
            ))
        })
        .collect::<Result<Vec<_>, Failure>>()?;
    let swatches = INKS.map(|name| {
        let color = format!(r#"<div style="background:var(--tp-{name})"></div>"#);
        format!(r#"<figure class="g-swatch">{color}<figcaption>--tp-{name}</figcaption></figure>"#)
    });
    let spin = format!(
        r#"<span class="d-spin tp-spin">{}</span>"#,
        icon("yukleniyor")?
    );
    let check = format!(
        r#"<span class="d-check tp-check-draw">{}</span>"#,
        icon("onay")?
    );
    let demos = [
        (
            "tp-press",
            "Basma geri bildirimi",
            r#"<button class="d-btn tp-press">Bas</button>"#,
        ),
        ("tp-spin", "Bağlanıyor", &spin),
        ("tp-check-draw", "Onaylandı", &check),
        (
            "tp-fade-in",
            "Yumuşak giriş",
            r#"<span class="d-chip tp-fade-in">Tahtada açıldı</span>"#,
        ),
    ]
    .map(|(class, label, html)| {
        let caption = format!("<figcaption>{label}<code>.{class}</code></figcaption>");
        format!(r#"<figure class="g-demo"><div>{html}</div>{caption}</figure>"#)
    });
    Ok(PAGE
        .replace(
            "@@tokens@@",
            &repo::read(root, "packages/theme/src/tokens.css")?,
        )
        .replace(
            "@@animations@@",
            &repo::read(root, "packages/assets/animations/index.css")?,
        )
        .replace("@@inks@@", &INKS.len().to_string())
        .replace("@@swatches@@", &swatches.join("\n"))
        .replace("@@demos@@", &demos.join("\n"))
        .replace("@@count@@", &names.len().to_string())
        .replace("@@icons@@", &icons.join("\n")))
}

pub fn run(root: &Path) -> Done {
    fs::write(root.join("packages/assets/gallery.html"), page(root)?)?;
    println!("gallery.html written");
    Ok(())
}
