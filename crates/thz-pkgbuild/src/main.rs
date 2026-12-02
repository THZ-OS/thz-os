//! Host CLI tool (`thz-pkgbuild`) to pack, inspect, and verify `.thzpkg` archives.

use std::env;
use std::fs;
use std::path::{Path, PathBuf};
use thz_pkg::{PkgFile, PkgManifest, ThzPkg};

fn main() {
    let args: Vec<String> = env::args().collect();
    let sub = args.get(1).map(|s| s.as_str()).unwrap_or("help");

    match sub {
        "pack" => {
            let mut dir: Option<PathBuf> = None;
            let mut out: Option<PathBuf> = None;
            let mut name = String::new();
            let mut version = String::from("1.0.0");
            let mut arch = String::from("noarch");
            let mut description = String::from("THZ-BSD package");
            let mut depends: Vec<String> = Vec::new();

            let mut i = 2;
            while i < args.len() {
                match args[i].as_str() {
                    "--dir" if i + 1 < args.len() => {
                        dir = Some(PathBuf::from(&args[i + 1]));
                        i += 2;
                    }
                    "--out" if i + 1 < args.len() => {
                        out = Some(PathBuf::from(&args[i + 1]));
                        i += 2;
                    }
                    "--name" if i + 1 < args.len() => {
                        name = args[i + 1].clone();
                        i += 2;
                    }
                    "--version" if i + 1 < args.len() => {
                        version = args[i + 1].clone();
                        i += 2;
                    }
                    "--arch" if i + 1 < args.len() => {
                        arch = args[i + 1].clone();
                        i += 2;
                    }
                    "--desc" if i + 1 < args.len() => {
                        description = args[i + 1].clone();
                        i += 2;
                    }
                    "--depends" if i + 1 < args.len() => {
                        depends = args[i + 1]
                            .split(',')
                            .map(|s| s.trim().to_string())
                            .filter(|s| !s.is_empty())
                            .collect();
                        i += 2;
                    }
                    _ => i += 1,
                }
            }

            let dir = dir.expect("missing --dir <src>");
            let out = out.expect("missing --out <file.thzpkg>");
            assert!(!name.is_empty(), "missing --name <pkg>");

            let mut files = Vec::new();
            collect_host_files(&dir, &dir, &mut files);

            let pkg = ThzPkg {
                manifest: PkgManifest {
                    name,
                    version,
                    arch,
                    description,
                    maintainer: "thz-pkgbuild".into(),
                    license: "BSD-2-Clause".into(),
                    depends,
                },
                files,
            };
            let encoded = pkg.encode();
            fs::write(&out, &encoded).expect("failed to write .thzpkg");
            println!("Packed {} ({} bytes, {} files)", out.display(), encoded.len(), pkg.files.len());
        }
        "inspect" => {
            let path = args.get(2).expect("usage: thz-pkgbuild inspect <file.thzpkg>");
            let bytes = fs::read(path).expect("failed to read file");
            let pkg = ThzPkg::decode(&bytes).expect("invalid .thzpkg");
            println!(
                "Name: {}\nVersion: {}\nArch: {}\nDepends: {}\nDesc: {}\nFiles ({}):",
                pkg.manifest.name,
                pkg.manifest.version,
                pkg.manifest.arch,
                if pkg.manifest.depends.is_empty() {
                    "none".into()
                } else {
                    pkg.manifest.depends.join(", ")
                },
                pkg.manifest.description,
                pkg.files.len()
            );
            for f in &pkg.files {
                println!("  {:04o}  {:>7}  {}", f.mode, f.data.len(), f.path);
            }
        }
        "verify" => {
            let path = args.get(2).expect("usage: thz-pkgbuild verify <file.thzpkg>");
            let bytes = fs::read(path).expect("failed to read file");
            match thz_pkg::decode_any(&bytes, path) {
                Ok(pkg) => println!("OK: {} (valid, {} files)", pkg.summary_line(), pkg.files.len()),
                Err(e) => {
                    eprintln!("FAILED: {}", e);
                    std::process::exit(1);
                }
            }
        }
        "convert" => {
            let src = args.get(2).expect("usage: thz-pkgbuild convert <in.deb|rpm|tar> <out.thzpkg>");
            let dst = args.get(3).expect("usage: thz-pkgbuild convert <in.deb|rpm|tar> <out.thzpkg>");
            let bytes = fs::read(src).expect("failed to read source package");
            match thz_pkg::convert_to_thzpkg(&bytes, src) {
                Ok(out_bytes) => {
                    fs::write(dst, &out_bytes).expect("failed to write output .thzpkg");
                    println!("Converted {} -> {} ({} bytes)", src, dst, out_bytes.len());
                }
                Err(e) => {
                    eprintln!("FAILED: {}", e);
                    std::process::exit(1);
                }
            }
        }
        _ => {
            println!(
                "thz-pkgbuild — THZ-BSD .thzpkg archive tool\n\
                 Usage:\n\
                   thz-pkgbuild pack --dir <src> --out <out.thzpkg> --name <n> --version <v> [--desc <d>] [--depends <a,b>]\n\
                   thz-pkgbuild convert <in.deb|rpm|tar> <out.thzpkg>\n\
                   thz-pkgbuild inspect <file.thzpkg>\n\
                   thz-pkgbuild verify <file>"
            );
        }
    }
}

fn collect_host_files(root: &Path, dir: &Path, out: &mut Vec<PkgFile>) {
    for entry in fs::read_dir(dir).expect("read_dir failed") {
        let entry = entry.expect("dir entry failed");
        let p = entry.path();
        if p.is_dir() {
            collect_host_files(root, &p, out);
        } else if p.is_file() {
            let rel = p.strip_prefix(root).unwrap();
            let vfs_path = format!("/{}", rel.to_string_lossy().replace('\\', "/"));
            let data = fs::read(&p).expect("read file failed");
            let mode = if vfs_path.contains("/bin/") { 0o755 } else { 0o644 };
            out.push(PkgFile {
                path: vfs_path,
                mode,
                data,
            });
        }
    }
}
