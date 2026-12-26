use std::{fs, path::Path};
fn walk(p: &Path, out: &mut String) {
    let mut list = fs::read_dir(p)
        .unwrap()
        .map(|e| e.unwrap().path())
        .collect::<Vec<_>>();
    list.sort();
    for p in list {
        if p.is_dir() {
            walk(&p, out)
        } else {
            let name = p
                .strip_prefix("pack")
                .unwrap()
                .to_str()
                .unwrap()
                .replace('\\', "/");
            out.push_str(&format!("({name:?},include_bytes!(concat!(env!(\"CARGO_MANIFEST_DIR\"),\"/pack/\",{name:?}))),\n"));
        }
    }
}
fn main() {
    if std::env::var("TARGET").unwrap() == "x86_64-pc-windows-gnu" {
        println!("cargo:rerun-if-changed=studio.ico");
        println!("cargo:rerun-if-changed=win.rc");
        let obj = Path::new(&std::env::var("OUT_DIR").unwrap()).join("studio.o");
        assert!(std::process::Command::new("x86_64-w64-mingw32-windres")
            .arg("win.rc")
            .arg(&obj)
            .status()
            .unwrap()
            .success());
        println!("cargo:rustc-link-arg={}", obj.display());
    }
    println!("cargo:rerun-if-changed=pack");
    let mut out = String::from("static PACK:&[(&str,&[u8])]=&[\n");
    walk(Path::new("pack"), &mut out);
    out.push_str("];");
    println!("cargo:rerun-if-changed=studio_sounds");
    out.push_str("static STUDIO_SOUNDS:&[(&str,&[u8])]=&[\n");
    let mut files = fs::read_dir("studio_sounds")
        .unwrap()
        .map(|f| f.unwrap().file_name().into_string().unwrap())
        .collect::<Vec<_>>();
    files.sort();
    for file in files.iter().filter(|n| n.ends_with(".ogg")) {
        let p = format!("studio_sounds/{file}");
        out.push_str(&format!(
            "({p:?},include_bytes!(concat!(env!(\"CARGO_MANIFEST_DIR\"),\"/\",{p:?}))),\n"
        ));
    }
    out.push_str("];");
    fs::write(
        Path::new(&std::env::var("OUT_DIR").unwrap()).join("assets.rs"),
        out,
    )
    .unwrap();
}
