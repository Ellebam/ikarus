use flate2::{Compression, write::GzEncoder};
use sha2::{Digest, Sha256};
use std::fs;
use std::io::{self, Write};
use std::path::{Path, PathBuf};

fn collect(path: &Path, files: &mut Vec<PathBuf>) -> io::Result<()> {
    for entry in fs::read_dir(path)? {
        let entry = entry?;
        let kind = entry.file_type()?;
        if kind.is_dir() {
            collect(&entry.path(), files)?;
        } else if kind.is_file() {
            files.push(entry.path());
        } else {
            return Err(io::Error::other("expected regular web assets"));
        }
    }
    Ok(())
}

/// The Star Map page files stand beside their tests. The list names the ones that the program serves.
fn page(files: &mut Vec<(PathBuf, PathBuf)>) -> io::Result<()> {
    let root = Path::new("../../host/ikarus");
    let list = root.join("page-files.txt");
    println!("cargo::rerun-if-changed={}", list.display());
    for file in fs::read_to_string(&list)?.lines() {
        let path = root.join(file);
        println!("cargo::rerun-if-changed={}", path.display());
        let name = Path::new("ikarus").join(file);
        if file.contains('/')
            || !fs::symlink_metadata(&path).is_ok_and(|info| info.is_file())
            || files.iter().any(|(other, _)| *other == name)
        {
            return Err(io::Error::other(format!(
                "expected one regular page file for {file:?} in {}",
                list.display()
            )));
        }
        files.push((name, path));
    }
    Ok(())
}

fn main() -> io::Result<()> {
    let root = Path::new("../../assets/web");
    println!("cargo::rerun-if-changed={}", root.display());
    let out = PathBuf::from(std::env::var_os("OUT_DIR").unwrap());
    let mut found = Vec::new();
    collect(root, &mut found)?;
    let mut files: Vec<_> = found
        .into_iter()
        .map(|path| (path.strip_prefix(root).unwrap().to_owned(), path))
        .collect();
    page(&mut files)?;
    files.sort();
    let mut index = fs::File::create(out.join("web.rs"))?;
    writeln!(index, "&[")?;
    for (name, path) in files {
        let name = name.to_str().expect("UTF-8 asset path");
        let bytes = fs::read(&path)?;
        let digest = Sha256::digest(&bytes)
            .iter()
            .map(|b| format!("{b:02x}"))
            .collect::<String>();
        fs::write(out.join(&digest), &bytes)?;
        let mut gzip = GzEncoder::new(Vec::new(), Compression::best());
        gzip.write_all(&bytes)?;
        fs::write(out.join(format!("{digest}.gz")), gzip.finish()?)?;
        writeln!(
            index,
            r#"Asset {{ name: {name:?}, digest: "{digest}", raw: include_bytes!("{digest}"), gzip: include_bytes!("{digest}.gz") }},"#
        )?;
    }
    writeln!(index, "]")
}
