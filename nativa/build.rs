fn main() {
    println!("cargo:rerun-if-changed=notas.ico");
    println!("cargo:rerun-if-changed=Notas.manifest");
    winresource::WindowsResource::new()
        .set_icon("notas.ico")
        .set_manifest_file("Notas.manifest")
        .set("FileDescription", "Notas")
        .set("ProductName", "Notas")
        .set("InternalName", "Notas")
        .set("OriginalFilename", "Notas.exe")
        .compile()
        .unwrap();
}
