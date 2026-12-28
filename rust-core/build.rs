// Pin the code and dependency graph that produced an evaluation.
use sha2::{Digest, Sha256};
use std::{env, fs, path::Path, process::Command};

fn include(h: &mut Sha256, p: &Path) {
    if p.is_dir() {
        let mut entries: Vec<_> = fs::read_dir(p)
            .unwrap()
            .map(|e| e.unwrap().path())
            .collect();
        entries.sort();
        for f in entries {
            include(h, &f);
        }
    } else {
        h.update(p.to_str().unwrap().replace('\\', "/").as_bytes());
        h.update(Sha256::digest(fs::read(p).unwrap()));
    }
}
fn main() {
    let mut h = Sha256::new();
    for name in [
        "src",
        "data",
        "Cargo.toml",
        "Cargo.lock",
        "build.rs",
        "../skills-core/src",
        "../skills-core/data",
        "../skills-core/Cargo.toml",
    ] {
        println!("cargo:rerun-if-changed={name}");
        include(&mut h, Path::new(name));
    }
    h.update(env::var("TARGET").unwrap());
    h.update(
        Command::new(env::var_os("RUSTC").unwrap())
            .arg("-V")
            .output()
            .unwrap()
            .stdout,
    );
    println!("cargo:rustc-env=KRYZZ_ENGINE={:x}", h.finalize());
}
