fn main() {
    println!("cargo:rerun-if-changed=src/native.m");
    let obj = format!("{}/native.o", std::env::var("OUT_DIR").unwrap());
    assert!(std::process::Command::new("clang")
        .args(["-fobjc-arc", "-O2", "-c", "src/native.m", "-o", &obj])
        .status()
        .unwrap()
        .success());
    println!("cargo:rustc-link-arg={obj}");
    for lib in [
        "ScreenCaptureKit",
        "CoreMedia",
        "CoreVideo",
        "ImageIO",
        "ApplicationServices",
        "AppKit",
    ] {
        println!("cargo:rustc-link-lib=framework={lib}");
    }
}
