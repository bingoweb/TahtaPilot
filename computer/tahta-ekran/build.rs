fn main() {
    println!("cargo::rerun-if-changed=assets/tahta-ekran.ico");
    // The program's icon and its name in the Task Manager.
    #[cfg(windows)]
    winresource::WindowsResource::new()
        .set_icon("assets/tahta-ekran.ico")
        .set("FileDescription", "Tahta ekranı")
        .set("ProductName", "TahtaPilot")
        .compile()
        .expect("the Windows resource compiler (rc.exe) runs");
}
