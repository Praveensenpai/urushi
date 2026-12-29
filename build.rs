fn main() -> Result<(), Box<dyn std::error::Error>> {
    #[cfg(windows)]
    {
        println!("cargo:rerun-if-changed=assets/urushi.ico");
        winresource::WindowsResource::new()
            .set_icon("assets/urushi.ico")
            .set("ProductName", "Urushi")
            .set("FileDescription", "Urushi video comparison and encoding")
            .compile()?;
    }
    slint_build::compile("ui/app.slint")?;
    Ok(())
}
