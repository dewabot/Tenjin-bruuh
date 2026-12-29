fn main() {
    #[cfg(windows)]
    {
        let mut res = winresource::WindowsResource::new();
        if let Ok(toolkit_dir) = std::env::var("RC_TOOLKIT_DIR") {
            res.set_toolkit_path(&toolkit_dir);
        }
        let icon_path = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("icons/icon.ico")
            .to_string_lossy()
            .replace('\\', "/");
        res.set_icon(&icon_path);

        let version = env!("CARGO_PKG_VERSION");
        res.set("CompanyName", "TENJIN CLIENT");
        res.set("ProductName", "TENJIN CLIENT");
        res.set("FileDescription", "TENJIN CLIENT Minecraft Launcher");
        res.set("LegalCopyright", "(c) 2026 kato nishio");
        res.set("OriginalFilename", "tenjinclient_app.exe");
        res.set("InternalName", "tenjinclient_app");
        res.set("FileVersion", version);
        res.set("ProductVersion", version);

        res.compile()
            .expect("failed to embed Windows icon resource");
    }
}
