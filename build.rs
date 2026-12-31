fn main() {
    let mut r = winresource::WindowsResource::new();
    r.set_icon_with_id("assets/icon.ico", "1");
    r.set("FileDescription", "StikRemap");
    r.set("ProductName", "StikRemap");
    r.set("CompanyName", "Sandy Mind");
    r.set("LegalCopyright", "© 2026 Sandy Mind");
    r.set("OriginalFilename", "StikRemap.exe");
    r.compile().expect("ikon exe");
    println!("cargo:rerun-if-changed=assets/icon.ico");
}
