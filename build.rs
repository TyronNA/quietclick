fn main() {
    for name in ["native", "sky"] {
        let src = format!("src/{name}.m");
        println!("cargo:rerun-if-changed={src}");
        let obj = format!("{}/{name}.o", std::env::var("OUT_DIR").unwrap());
        assert!(std::process::Command::new("clang")
            .args(["-fobjc-arc", "-O2", "-c", &src, "-o", &obj])
            .status()
            .unwrap()
            .success());
        println!("cargo:rustc-link-arg={obj}");
    }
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
