fn main() {
    let config = slint_build::CompilerConfiguration::new().with_style("fluent".into());
    slint_build::compile_with_config("ui/app.slint", config).expect("Slint UI failed to compile");

    #[cfg(windows)]
    {
        let mut res = winresource::WindowsResource::new();
        res.set_icon("../packaging/windows/waves.ico");
        res.set("FileDescription", "Waves media player");
        res.set("ProductName", "Waves");
        res.set(
            "LegalCopyright",
            "Waves contributors. GPL-3.0-or-later. Uses libVLC from the VideoLAN project.",
        );
        res.compile().expect("Windows resources failed to compile");
    }
}
