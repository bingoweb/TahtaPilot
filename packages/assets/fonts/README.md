# Playpen Sans Turkish subset

Source: https://raw.githubusercontent.com/google/fonts/ebbb3280531811fef797aa5faea6cbf811d1f7a4/ofl/playpensans/PlaypenSans%5Bwght%5D.ttf

Pinned Google Fonts commit: `ebbb3280531811fef797aa5faea6cbf811d1f7a4`.
License: SIL Open Font License 1.1 (https://raw.githubusercontent.com/google/fonts/ebbb3280531811fef797aa5faea6cbf811d1f7a4/ofl/playpensans/OFL.txt).

From the repository root, with the downloaded TTF outside the repository:

```sh
uvx --from "fonttools[woff]==4.69.1" pyftsubset "<downloaded file>" --unicodes="U+0020-007E,U+00A0-00FF,U+011E-011F,U+0130-0131,U+015E-015F,U+2013-2014,U+2018-201F,U+2026,U+20BA,U+2190-2193,U+2212" --flavor=woff2 --layout-features-=calt --output-file=packages/assets/fonts/playpen-sans-tr.woff2
```

The phone uses this subset; the board retains the full font package.
