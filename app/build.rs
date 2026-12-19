fn main() {
    slint_build::compile("ui/app.slint").expect("Slint UI failed to compile");

    #[cfg(windows)]
    {
        let mut res = winresource::WindowsResource::new();
        res.set_icon("../packaging/windows/waves.ico");
        res.set("FileDescription", "Waves media player");
        res.set("ProductName", "Waves");
        res.set("LegalCopyright", "Waves contributors. GPL-3.0-or-later. Uses libVLC from the VideoLAN project.");
        res.compile().expect("Windows resources failed to compile");
    }
}
