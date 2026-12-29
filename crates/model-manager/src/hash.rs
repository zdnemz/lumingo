use std::fs::File;
use std::io::Read;
use std::path::Path;

use sha2::{Digest, Sha256};
use speech::CancelFlag;

use crate::error::ModelError;

pub(crate) fn to_hex(bytes: &[u8]) -> String {
    use std::fmt::Write;
    bytes.iter().fold(String::with_capacity(64), |mut out, b| {
        // Writing to a String cannot fail.
        let _ = write!(out, "{b:02x}");
        out
    })
}

/// SHA-256 of a file as lowercase hexadecimal, read in blocks so a model of
/// several hundred megabytes never sits in memory. Checks `cancel` per block.
pub(crate) fn sha256_file(path: &Path, cancel: &CancelFlag) -> Result<String, ModelError> {
    let mut file =
        File::open(path).map_err(|e| ModelError::io(format!("opening {}", path.display()), e))?;
    let mut hasher = Sha256::new();
    let mut block = vec![0_u8; 256 * 1024];
    loop {
        if cancel.is_cancelled() {
            return Err(ModelError::Cancelled);
        }
        let n = file
            .read(&mut block)
            .map_err(|e| ModelError::io(format!("reading {}", path.display()), e))?;
        if n == 0 {
            break;
        }
        hasher.update(&block[..n]);
    }
    Ok(to_hex(&hasher.finalize()))
}

/// The `size_bytes` and `files` lines of a manifest entry, measured from the
/// files in `folder`.
pub fn files_of_folder(folder: &Path) -> Result<String, ModelError> {
    let mut paths = Vec::new();
    let mut folders = vec![folder.to_path_buf()];
    while let Some(current) = folders.pop() {
        let failed = |e| ModelError::io(format!("reading {}", current.display()), e);
        for entry in std::fs::read_dir(&current).map_err(failed)? {
            let path = entry.map_err(failed)?.path();
            if path.is_dir() {
                folders.push(path);
            } else {
                paths.push(path);
            }
        }
    }
    paths.sort();
    let mut total = 0;
    let mut lines = String::new();
    for path in paths {
        let size = path
            .metadata()
            .map_err(|e| ModelError::io(format!("reading {}", path.display()), e))?
            .len();
        total += size;
        let sum = sha256_file(&path, &CancelFlag::new())?;
        // The manifest writes a path with / on every system.
        let inside = path.strip_prefix(folder).unwrap_or(&path);
        let parts: Vec<_> = inside.iter().map(|p| p.to_string_lossy()).collect();
        let name = parts.join("/");
        lines += &format!("  {{ path = {name:?}, sha256 = \"{sum}\", size_bytes = {size} }},\n");
    }
    Ok(format!("size_bytes = {total}\nfiles = [\n{lines}]\n"))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_folder_becomes_the_files_of_an_entry() {
        let dir = tempfile::tempdir().unwrap();
        std::fs::create_dir(dir.path().join("data")).unwrap();
        std::fs::write(dir.path().join("data/b.txt"), "abc").unwrap();
        std::fs::write(dir.path().join("a.onnx"), "").unwrap();
        let text = files_of_folder(dir.path()).unwrap();
        let read: toml::Table = text.parse().unwrap();
        assert_eq!(read["size_bytes"].as_integer(), Some(3));
        let files = read["files"].as_array().unwrap();
        assert_eq!(files[0]["path"].as_str(), Some("a.onnx"));
        assert_eq!(files[1]["path"].as_str(), Some("data/b.txt"));
        assert_eq!(
            files[1]["sha256"].as_str(),
            Some("ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad")
        );
    }

    #[test]
    fn matches_the_published_sha256_of_abc() {
        // FIPS 180-2 test vector for "abc".
        let dir = tempfile::tempdir().expect("tempdir");
        let path = dir.path().join("abc.txt");
        std::fs::write(&path, b"abc").expect("write");
        assert_eq!(
            sha256_file(&path, &CancelFlag::new()).expect("hash"),
            "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad"
        );
    }

    #[test]
    fn the_empty_file_has_the_known_digest() {
        let dir = tempfile::tempdir().expect("tempdir");
        let path = dir.path().join("empty");
        std::fs::write(&path, b"").expect("write");
        assert_eq!(
            sha256_file(&path, &CancelFlag::new()).expect("hash"),
            "e3b0c44298fc1c149afbf4c8996fb92427ae41e4649b934ca495991b7852b855"
        );
    }

    #[test]
    fn a_cancelled_hash_stops() {
        let dir = tempfile::tempdir().expect("tempdir");
        let path = dir.path().join("x");
        std::fs::write(&path, b"abc").expect("write");
        let cancel = CancelFlag::new();
        cancel.cancel();
        assert!(matches!(
            sha256_file(&path, &cancel),
            Err(ModelError::Cancelled)
        ));
    }
}
