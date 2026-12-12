fn main() {
    println!("cargo:rerun-if-changed=assets/freehand.ico");
    winresource::WindowsResource::new()
        .set_icon("assets/freehand.ico")
        .set("ProductName", "Freehand Desktop")
        .set("FileDescription", "Freehand Desktop")
        .compile()
        .expect("Windows SDK resource compiler");
}
