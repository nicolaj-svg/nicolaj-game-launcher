fn main() {
    #[cfg(windows)]
    {
        let mut res = winresource::WindowsResource::new();
        res.set_icon("assets/icon.ico")
            .set("ProductName", "Allet wat man brocht")
            .set("FileDescription", "Allet wat man brocht")
            .set("OriginalFilename", "Allet wat man brocht.exe");
        if let Err(e) = res.compile() {
            println!("cargo:warning=icon not embedded: {e}");
        }
    }
}
