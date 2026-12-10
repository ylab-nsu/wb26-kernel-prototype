use llvm_tools::LlvmTools;
use std::env;
use std::path::PathBuf;
use std::process::Command;
use std::fs::File;

const USER_PACKAGE: &str = "user-programs";

fn main() {
    let out_dir = PathBuf::from(env::var("OUT_DIR").unwrap());
    let manifest_dir = PathBuf::from(env::var("CARGO_MANIFEST_DIR").unwrap());
    let workspace_root = manifest_dir.parent().unwrap();
    let target = env::var("TARGET").unwrap();
    let initramfs_path = out_dir.join("initramfs.tar");

    let llvm_tools = LlvmTools::new().expect("failed to find llvm-tools");
    let objcopy = llvm_tools
        .tool(&llvm_tools::exe("llvm-objcopy"))
        .expect("llvm-objcopy not found in llvm-tools");

    let link_script = manifest_dir.join("link_script.ld");
    println!("cargo:rustc-link-arg=-T{}", link_script.display());
    println!("cargo:rerun-if-changed=link_script.ld");

    let user_target_dir = &workspace_root.join("target").join(USER_PACKAGE);
    let mut user_cargo_args = vec![
        "build",
        "--package",
        USER_PACKAGE,
        "--target",
        &target
    ];

    let profile = env::var("PROFILE").unwrap();
    match profile.as_str() {
        "debug" => {}
        "release" => user_cargo_args.push("--release"),
        p => {
            panic!("Unknown profile: {p}")
        }
    }

    let status = Command::new("cargo")
        .args(&user_cargo_args)
        .env("CARGO_TARGET_DIR", &user_target_dir)
        .status();
    if status.is_err() || !status.unwrap().success() {
        panic!("Failed to build {USER_PACKAGE} package");
    }

    let user_elf = workspace_root
        .join(user_target_dir)
        .join(&target)
        .join(profile)
        .join(format!("lib{}.a", USER_PACKAGE.replace("-", "_")));
    println!("cargo:rerun-if-changed={}", user_elf.to_str().unwrap());

    let status = Command::new(objcopy)
        .args(&[
            "--remove-section=.eh_frame",
            // "--remove-section=.note.*",
            "--prefix-symbols=__user_",
            user_elf.to_str().unwrap(),
            user_elf.to_str().unwrap(),
        ])
        .status();
    if status.is_err() || !status.unwrap().success() {
        panic!("Failed rename symbols");
    }

    let initramfs_files = [(workspace_root.join("README.md"), "/etc/README.md")];

    let initramfs_file = File::create(&initramfs_path).unwrap();
    let mut initramfs_builder = tar::Builder::new(initramfs_file);
    initramfs_builder.preserve_absolute(true);

    for (path, tar_path) in initramfs_files {
        initramfs_builder.append_path_with_name(&path, tar_path).unwrap();
        println!("cargo:rerun-if-changed={}", path.to_str().unwrap());
    }
    initramfs_builder.finish().unwrap();

    println!("cargo:rustc-link-arg={}", user_elf.to_str().unwrap());
    println!("cargo:rerun-if-changed=../{USER_PACKAGE}",);
    println!("cargo:rerun-if-changed=build.rs");
}
