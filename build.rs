use std::{env, fs, path::PathBuf, process::Command};

fn main() {
    println!("cargo:rerun-if-changed=assets/rustypub.ico");
    println!("cargo:rerun-if-changed=LICENSE");
    println!("cargo:rerun-if-env-changed=WINDRES");
    let target = env::var("TARGET").unwrap();
    if !target.contains("-windows-") {
        return;
    }

    let output = PathBuf::from(env::var_os("OUT_DIR").unwrap());
    let root = PathBuf::from(env::var_os("CARGO_MANIFEST_DIR").unwrap());
    let resource_path = |name| root.join(name).display().to_string().replace('\\', "\\\\");
    let resource = output.join("rustypub.rc");
    fs::write(
        &resource,
        format!(
            "1 ICON \"{}\"\r\n1 RCDATA \"{}\"\r\n",
            resource_path("assets/rustypub.ico"),
            resource_path("LICENSE"),
        ),
    )
    .unwrap();

    let (mut compiler, compiled) = if target.ends_with("windows-msvc") {
        let compiled = output.join("rustypub.res");
        let mut compiler = Command::new("rc.exe");
        compiler
            .arg("/nologo")
            .arg("/fo")
            .arg(&compiled)
            .arg(&resource);
        (compiler, compiled)
    } else {
        let arch = target.split('-').next().unwrap();
        let windres =
            env::var_os("WINDRES").unwrap_or_else(|| format!("{arch}-w64-mingw32-windres").into());
        let compiled = output.join("rustypub-resource.o");
        let mut compiler = Command::new(windres);
        compiler
            .arg("-i")
            .arg(&resource)
            .arg("-O")
            .arg("coff")
            .arg("-o")
            .arg(&compiled);
        (compiler, compiled)
    };
    let status = compiler
        .status()
        .expect("run the Windows resource compiler");
    assert!(status.success(), "compile RustyPub icon");
    println!("cargo:rustc-link-arg={}", compiled.display());
}
