fn main() {
    println!("cargo:rerun-if-changed=assets/icon.ico");
    let mut resource = winresource::WindowsResource::new();
    resource
        .set_icon_with_id("assets/icon.ico", "1")
        .set("ProductName", "OpenFree")
        .set("FileDescription", "OpenFree");
    resource.compile().expect("embed the app icon");
}
