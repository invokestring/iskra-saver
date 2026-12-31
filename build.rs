use std::env;

const RLOTTIE_SOURCE: &str = "vendor/rlottie";

fn main() {
    println!("cargo:rerun-if-changed={RLOTTIE_SOURCE}");
    let destination = cmake::Config::new(RLOTTIE_SOURCE)
        .profile("Release")
        .define("BUILD_SHARED_LIBS", "OFF")
        .define("LOTTIE_MODULE", "OFF")
        .define("LOTTIE_TEST", "OFF")
        .define("CMAKE_POLICY_VERSION_MINIMUM", "3.5")
        .build_target("rlottie")
        .build();
    let build_dir = destination.join("build");
    println!("cargo:rustc-link-search=native={}", build_dir.display());
    println!(
        "cargo:rustc-link-search=native={}",
        build_dir.join("Release").display()
    );
    println!("cargo:rustc-link-lib=static=rlottie");
    match (
        env::var("CARGO_CFG_TARGET_ENV").as_deref(),
        env::var("CARGO_CFG_TARGET_OS").as_deref(),
    ) {
        (Ok("msvc"), _) => {}
        (_, Ok("macos")) => println!("cargo:rustc-link-lib=dylib=c++"),
        _ => println!("cargo:rustc-link-lib=dylib=stdc++"),
    }
}
