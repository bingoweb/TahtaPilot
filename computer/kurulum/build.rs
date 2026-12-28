//! A release build carries the three programs, built before it; the README of
//! "Tahta ekranı" has the commands. Checking the code needs none of them.

use std::{env, fmt::Write as _, fs, path::PathBuf};

const PROGRAMS: [&str; 3] = [
    "computer/tahta-ekran/target/release/tahta-ekran.exe",
    "server/target/release/tp-lab.exe",
    "server/target/release/tp-tunel.exe",
];

#[cfg(windows)]
const ICON: &str = "../tahta-ekran/assets/tahta-ekran.ico";

fn main() {
    println!("cargo::rerun-if-changed=build.rs");
    #[cfg(windows)]
    {
        let mut about = winresource::WindowsResource::new();
        about
            .set("FileDescription", "Tahta ekranı kurulumu")
            .set("ProductName", "TahtaPilot");
        // The crate is also checked on its own, without its neighbour.
        if fs::exists(ICON).unwrap() {
            about.set_icon(ICON);
        }
        about
            .compile()
            .expect("the Windows resource compiler (rc.exe) runs");
    }
    let root = PathBuf::from(env::var("CARGO_MANIFEST_DIR").unwrap()).join("../..");
    let mut files = String::new();
    if env::var("PROFILE").unwrap() == "release" {
        for program in PROGRAMS {
            let path = root.join(program);
            assert!(path.is_file(), "build {program} first");
            println!("cargo::rerun-if-changed={}", path.display());
            let name = path.file_name().unwrap().to_str().unwrap();
            let path = path.to_str().unwrap();
            writeln!(files, "({name:?}, include_bytes!({path:?})),").unwrap();
        }
    }
    let out = PathBuf::from(env::var("OUT_DIR").unwrap()).join("programs.rs");
    let list = format!("const PROGRAMS: &[(&str, &[u8])] = &[{files}];");
    fs::write(out, list).unwrap();
}
