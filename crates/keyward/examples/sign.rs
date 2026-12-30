//! Makes signed packages for the tests. The key is new each time and gone when this program ends.
//! Call: sign FOLDER VERSION=PROGRAM...

use std::error::Error;
use std::fs;
use std::path::Path;

use aws_lc_rs::signature::{Ed25519KeyPair, KeyPair};
use base64::Engine;
use base64::engine::general_purpose::STANDARD;

const MAGIC: &[u8] = b"keyward package 1\n";

fn main() -> Result<(), Box<dyn Error>> {
    let mut words = std::env::args().skip(1);
    let folder = words.next().ok_or("name a folder")?;
    let folder = Path::new(&folder);
    let pair = Ed25519KeyPair::generate()?;
    fs::write(
        folder.join("release.pub"),
        STANDARD.encode(pair.public_key()),
    )?;
    for word in words {
        let (version, program) = word.split_once('=').ok_or("write VERSION=PROGRAM")?;
        let signed = [version.as_bytes(), b"\n", &fs::read(program)?].concat();
        let signature = pair.sign(&[MAGIC, &signed].concat());
        let package = [MAGIC, signature.as_ref(), &signed].concat();
        fs::write(folder.join(format!("{version}.package")), package)?;
    }
    Ok(())
}
