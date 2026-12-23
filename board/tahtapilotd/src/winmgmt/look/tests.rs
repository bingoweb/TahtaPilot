//! Reading the desktop itself is tested beside the helper (`winscreen`).

use super::*;

#[test]
fn the_pictures_windows_brought_are_listed_and_nothing_else() {
    let dir = tempfile::tempdir().unwrap();
    for file in [
        "Wallpaper/Windows/img0.jpg",
        "Screen/b.PNG",
        "Wallpaper/a.txt",
        "4K/c.jpg",
    ] {
        let path = dir.path().join(file);
        std::fs::create_dir_all(path.parent().unwrap()).unwrap();
        std::fs::write(path, "x").unwrap();
    }
    let all = brought(dir.path());
    let names: Vec<&str> = all.iter().filter_map(|p| p.rsplit('/').next()).collect();
    assert_eq!(names, ["b.PNG", "img0.jpg"]);
    assert!(all.iter().all(|p| !p.contains('\\')));
}

#[test]
fn the_page_is_told_who_is_there_and_how_the_picture_fits() {
    let now =
        json!({ "user": "ogretmen", "wallpaper": "C:\\Windows\\a.jpg", "fit": "10", "tile": "0" });
    let there = said(Ok(now), &["C:/Windows/a.jpg".to_owned()]);
    assert_eq!(there["user"], "ogretmen");
    assert_eq!(there["wallpaper"], "C:/Windows/a.jpg");
    assert_eq!(there["style"], "zoom");
    assert_eq!(there["opens"], json!([]));
    assert_eq!(there["silent"], false);

    let other = json!({ "user": "a", "wallpaper": "C:\\WINDOWS\\a.jpg", "fit": "10", "tile": "0" });
    let listed = said(Ok(other), &["C:/Windows/a.jpg".to_owned()]);
    assert_eq!(listed["wallpaper"], "C:/Windows/a.jpg");

    let nobody = said(Err(Failure::new("oturum", "")), &[]);
    assert_eq!(
        (&nobody["opens"], &nobody["silent"]),
        (&Value::Null, &json!(false))
    );
    let mute = said(Err(Failure::new("ekran-yanitsiz", "")), &[]);
    assert_eq!(mute["silent"], true);

    for (fit_, tile, word) in [
        ("6", "0", Some("scaled")),
        ("2", "0", Some("stretched")),
        ("0", "0", Some("centered")),
        ("0", "1", None),
        ("22", "0", None),
    ] {
        assert_eq!(
            fit(&json!({ "fit": fit_, "tile": tile })),
            word,
            "{fit_} {tile}"
        );
    }
}

#[tokio::test]
async fn only_a_picture_that_is_there_and_a_known_fit_are_taken() {
    let dir = tempfile::tempdir().unwrap();
    let text = dir.path().join("a.txt");
    std::fs::write(&text, "x").unwrap();
    let page = |p: &Path| p.to_string_lossy().replace('\\', "/");
    let ask = async |what: &str, with: Value| answer(what, &with).await.unwrap_err().code;
    assert_eq!(ask("small", json!({ "path": page(&text) })).await, "istek");
    let gone = page(&dir.path().join("b.jpg"));
    assert_eq!(ask("wallpaper", json!({ "path": gone })).await, "yok");
    assert_eq!(
        ask("wallpaper", json!({ "path": "//server/a.jpg" })).await,
        "istek"
    );
    assert_eq!(ask("style", json!({ "style": "spanned" })).await, "istek");
}

#[tokio::test]
async fn a_thumbnail_is_made_of_a_picture() {
    let dir = tempfile::tempdir().unwrap();
    let file = dir.path().join("bir küçük.bmp");
    // One red pixel.
    let mut bmp = b"BM".to_vec();
    for number in [58_u32, 0, 54, 40, 1, 1] {
        bmp.extend(number.to_le_bytes());
    }
    bmp.extend(1_u16.to_le_bytes());
    bmp.extend(24_u16.to_le_bytes());
    for number in [0_u32, 4, 2835, 2835, 0, 0] {
        bmp.extend(number.to_le_bytes());
    }
    bmp.extend([0, 0, 255, 0]);
    std::fs::write(&file, bmp).unwrap();
    let path = file.to_string_lossy().replace('\\', "/");
    let got = answer("small", &json!({ "path": path })).await.unwrap();
    let got = got.as_str().unwrap();
    // A JPEG begins with these.
    assert!(got.starts_with("data:image/jpeg;base64,/9j/"), "{got}");
}
