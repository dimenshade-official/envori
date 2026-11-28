fn main() {
    slint_build::compile("ui/app.slint").expect("Failed to compile Slint UI");

    #[cfg(target_os = "windows")]
    {
        println!("cargo:rerun-if-changed=packaging/icons/envori.ico");
        let mut res = winresource::WindowsResource::new();
        res.set_icon("packaging/icons/envori.ico");
        res.set("ProductName", "Envori");
        res.set(
            "FileDescription",
            "Envori — .env Archive, AES-256 Encryption & Value Diff Utility",
        );
        res.set("CompanyName", "Voraprot Seesod");
        res.set("LegalCopyright", "MIT License - Voraprot Seesod");
        res.set("OriginalFilename", "envori.exe");
        res.compile()
            .expect("Failed to compile Windows icon & version resource");
    }
}
