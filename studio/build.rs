fn main() {
    #[cfg(windows)]
    {
        println!("cargo:rerun-if-changed=../branding/LayerAnvil.ico");
        winresource::WindowsResource::new()
            .set_icon("../branding/LayerAnvil.ico")
            .set("ProductName", "LayerAnvil")
            .set("FileDescription", "LayerAnvil Studio 08P")
            .compile()
            .expect("build Windows icon and version resources");
    }
}
