fn main() {
    #[cfg(target_os = "windows")]
    {
        let mut res = winres::WindowsResource::new();
        res.set_icon("../../assets/logo.ico");
        res.set("ProductName", "Vice Workstation");
        res.set(
            "FileDescription",
            "Vice Workstation — GTA VI / RAGE 9 Asset Studio & Modding Suite",
        );
        res.set("LegalCopyright", "Open Source (MIT / Apache-2.0)");
        let _ = res.compile();
    }
}
