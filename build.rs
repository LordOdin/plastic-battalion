fn main() {
    println!("cargo:rerun-if-changed=ui/CMakeLists.txt");
    println!("cargo:rerun-if-changed=ui/bridge.cpp");
    let out = cmake::Config::new("ui").profile("Release").static_crt(true).build_target("battalion_ui").build();
    println!("cargo:rustc-link-search=native={}/build/lib", out.display());
    for name in ["battalion_ui", "rmlui", "freetype"] {
        println!("cargo:rustc-link-lib=static={name}");
    }
    if std::env::var("CARGO_CFG_TARGET_OS").unwrap() == "linux" {
        println!("cargo:rustc-link-lib=stdc++");
    }
}
