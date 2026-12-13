use std::env;
use std::path::PathBuf;
use std::process::Command;
use std::fs::File;

const USER_PACKAGES: [&str; 5] = ["user1", "scull-user", "og-process", "user2", "fork-bomb"];
const INIT_PACKAGE: &str = "init";

fn main() {
    let out_dir = PathBuf::from(env::var("OUT_DIR").unwrap());
    let manifest_dir = PathBuf::from(env::var("CARGO_MANIFEST_DIR").unwrap());
    let target = env::var("TARGET").unwrap();
    let initramfs_path = out_dir.join("initramfs.tar");

    let link_script = manifest_dir.join("link_script.ld");
    println!("cargo:rustc-link-arg=-T{}", link_script.display());
    println!("cargo:rerun-if-changed=link_script.ld");

    let init_target_dir = &out_dir;
    let user_target_dir = &out_dir.join("user_programs");

    let mut common_cargo_args = vec![
        "build",
        "--target",
        &target
    ];

    let profile = env::var("PROFILE").unwrap();
    match profile.as_str() {
        "debug" => {}
        "release" => common_cargo_args.push("--release"),
        p => {
            panic!("Unknown profile: {p}")
        }
    }

    let mut cargo_args = common_cargo_args.clone();
    cargo_args.push("--package");
    cargo_args.push(INIT_PACKAGE);

    let status = Command::new("cargo")
        .args(cargo_args)
        .env("CARGO_TARGET_DIR", init_target_dir)
        .status();
    if status.is_err() || !status.unwrap().success() {
        panic!("Failed to build {INIT_PACKAGE} package");
    }
    println!("cargo:rerun-if-changed=../{INIT_PACKAGE}");

    for user_pkg in USER_PACKAGES {
        let mut cargo_args = common_cargo_args.clone();
        cargo_args.push("--package");
        cargo_args.push(user_pkg);

        let status = Command::new("cargo")
            .args(cargo_args)
            .env("CARGO_TARGET_DIR", &user_target_dir)
            .status();
        if status.is_err() || !status.unwrap().success() {
            panic!("Failed to build {user_pkg} package");
        }

        println!("cargo:rerun-if-changed=../user-programs/{user_pkg}");
    }

    let mut initramfs_files: std::vec::Vec<(PathBuf, String)> = std::vec::Vec::new();

    for user_pkg in USER_PACKAGES {
        initramfs_files.push((
            user_target_dir.join(&target).join(&profile).join(user_pkg),
            format!("/usr/bin/{}", user_pkg),
        ));
    }
    initramfs_files.push((
        init_target_dir.join(&target).join(&profile).join(INIT_PACKAGE),
        format!("/bin/init"),
    ));

    let initramfs_file = File::create(&initramfs_path).unwrap();
    let mut initramfs_builder = tar::Builder::new(initramfs_file);
    initramfs_builder.preserve_absolute(true);

    for (path, tar_path) in initramfs_files {
        initramfs_builder.append_path_with_name(&path, tar_path).unwrap();
        println!("cargo:rerun-if-changed={}", path.to_str().unwrap());
    }
    initramfs_builder.finish().unwrap();

    println!("cargo:rerun-if-changed=build.rs");
}
