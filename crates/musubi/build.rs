//! Gives the programs their icon and the details Windows shows in their properties.

fn main() -> std::io::Result<()> {
    println!("cargo:rerun-if-changed=../../packaging/musubi.ico");
    winresource::WindowsResource::new()
        .set_icon("../../packaging/musubi.ico")
        .set("ProductName", "Musubi")
        .set("FileDescription", "Musubi")
        .set("LegalCopyright", "MIT License")
        .compile()
}
