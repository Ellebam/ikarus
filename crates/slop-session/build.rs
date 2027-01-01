use std::{env, fs, path::Path};

/// The census counts skills by name, so it needs the delivered ones and their older names.
fn main() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../assets/skills");
    println!("cargo::rerun-if-changed={}", root.display());
    let mut skills = Vec::new();
    for entry in fs::read_dir(&root).unwrap() {
        let folder = entry.unwrap().path();
        let Ok(text) = fs::read_to_string(folder.join("SKILL.md")) else {
            continue;
        };
        let name = folder.file_name().unwrap().to_str().unwrap().to_owned();
        let head = text.split("\n---").next().unwrap();
        let other = head.lines().find_map(|line| line.strip_prefix("name: "));
        let other = other.map_or(name.clone(), |other| other.trim().to_owned());
        skills.push((name, other));
    }
    skills.sort();
    let out = Path::new(&env::var_os("OUT_DIR").unwrap()).join("skills.rs");
    fs::write(out, format!("&{skills:?}")).unwrap();
}
