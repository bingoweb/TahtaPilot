fn main() {
    println!("cargo::rerun-if-changed=assets/tahta-ekran.ico");
    // The program's icon and its name in the Task Manager.
    #[cfg(windows)]
    {
        winresource::WindowsResource::new()
            .set_icon("assets/tahta-ekran.ico")
            .set("FileDescription", "Tahta ekranı")
            .set("ProductName", "TahtaPilot")
            .compile()
            .expect("the Windows resource compiler (rc.exe) runs");
        dashboard();
    }
}

/// Builds the files of `ui/dist` into the program.
#[cfg(windows)]
fn dashboard() {
    use std::{env, fmt::Write as _, fs, path::PathBuf};

    let dist = PathBuf::from(env::var("CARGO_MANIFEST_DIR").unwrap()).join("ui/dist");
    println!("cargo::rerun-if-changed=ui/dist");
    let mut waiting = vec![dist.clone()];
    let mut files = String::new();
    while let Some(dir) = waiting.pop() {
        let Ok(entries) = fs::read_dir(&dir) else {
            // Checking the code needs no pages; the program that is installed does.
            assert!(
                env::var("PROFILE").unwrap() != "release",
                "{} is missing; build the dashboard first: pnpm --filter @tahtapilot/yonetim build",
                dir.display()
            );
            println!("cargo::warning=ui/dist is missing, the dashboard will be empty");
            break;
        };
        for entry in entries {
            let path = entry.unwrap().path();
            if path.is_dir() {
                waiting.push(path);
                continue;
            }
            println!("cargo::rerun-if-changed={}", path.display());
            let name = path.strip_prefix(&dist).unwrap().to_str().unwrap();
            let name = name.replace(std::path::MAIN_SEPARATOR, "/");
            let path = path.to_str().unwrap();
            writeln!(
                files,
                "({:?}, include_bytes!({path:?})),",
                format!("/{name}")
            )
            .unwrap();
        }
    }
    let out = PathBuf::from(env::var("OUT_DIR").unwrap()).join("ui.rs");
    fs::write(
        out,
        format!("const FILES: &[(&str, &[u8])] = &[\n{files}];\n"),
    )
    .unwrap();
}
