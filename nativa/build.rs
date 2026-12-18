fn main() {
    println!("cargo:rerun-if-changed=notas.ico");
    winresource::WindowsResource::new()
        .set_icon("notas.ico")
        .set("FileDescription", "Notas")
        .set("ProductName", "Notas")
        .set("InternalName", "Notas")
        .set("OriginalFilename", "Notas.exe")
        .compile()
        .unwrap();
}
