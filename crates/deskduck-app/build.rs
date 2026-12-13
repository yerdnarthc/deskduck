fn main() -> std::io::Result<()> {
    println!("cargo:rerun-if-changed=assets/app.ico");

    if std::env::var_os("CARGO_CFG_WINDOWS").is_some() {
        let mut res = winresource::WindowsResource::new();
        res.set_icon("assets/app.ico");
        res.set("ProductName", "DeskDuck");
        res.set(
            "FileDescription",
            "Automatic Windows audio ducking for your music app",
        );
        res.compile()?;
    }

    Ok(())
}
