//! Bounded streaming ingest. Only publish a complete local attachment, never its original path.
use serde_json::json;
use std::{
    env, fs,
    io::{self, Read, Write},
    os::unix::fs::{DirBuilderExt, OpenOptionsExt},
    path::Path,
};

const MAX_BYTES: u64 = 2 * 1024 * 1024 * 1024;
fn signature(ext: &str, b: &[u8]) -> bool {
    let brand = b.get(4..8);
    match ext {
        "mp4" | "m4v" | "mov" | "m4a" | "3gp" => {
            matches!(brand, Some(b"ftyp" | b"moov" | b"mdat" | b"wide"))
        }
        "mkv" | "webm" | "weba" => b.starts_with(&[0x1a, 0x45, 0xdf, 0xa3]),
        "avi" => b.starts_with(b"RIFF") && b.get(8..12) == Some(b"AVI "),
        "wav" => matches!(b.get(0..4), Some(b"RIFF" | b"RF64")) && b.get(8..12) == Some(b"WAVE"),
        "ogg" | "oga" | "opus" | "ogv" => b.starts_with(b"OggS"),
        "flac" => b.starts_with(b"fLaC"),
        "mp3" | "aac" => b.starts_with(b"ID3") || (b[0] == 255 && b[1] & 0xe0 == 0xe0),
        _ => false,
    }
}
pub fn ingest(ext: &str, size: u64) -> io::Result<()> {
    if !(12..=MAX_BYTES).contains(&size) {
        return Err(io::Error::other(
            "Media file must be between 12 bytes and 2 GiB",
        ));
    }
    let mut src = io::stdin().lock();
    let mut header = [0_u8; 12];
    src.read_exact(&mut header)?;
    if !signature(ext, &header) {
        return Err(io::Error::other(
            "Unsupported media or mismatched file signature",
        ));
    }
    let dir = Path::new("media");
    if let Err(e) = fs::DirBuilder::new().mode(0o700).create(dir)
        && e.kind() != io::ErrorKind::AlreadyExists
    {
        return Err(e);
    }
    if !dir.symlink_metadata()?.is_dir() {
        return Err(io::Error::other("Invalid media directory"));
    }
    let mut nonce = [0u8; 16];
    fs::File::open("/dev/urandom")?.read_exact(&mut nonce)?;
    let id = format!("{:032x}", u128::from_le_bytes(nonce));
    let tmp = dir.join(format!(".{id}.part"));
    let name = format!("{id}.{ext}");
    let dest = dir.join(&name);
    let mut file = fs::OpenOptions::new()
        .write(true)
        .create_new(true)
        .mode(0o600)
        .open(&tmp)?;
    let result = (|| {
        file.write_all(&header)?;
        if io::copy(&mut src.take(size - 11), &mut file)? != size - 12 {
            return Err(io::Error::other("Upload incomplete"));
        }
        file.sync_all()?;
        fs::hard_link(&tmp, &dest)
    })();
    fs::remove_file(tmp)?;
    result?;
    println!(
        "{}",
        json!({"path":env::current_dir()?.join(dest),"filename":name,"size":size})
    );
    Ok(())
}
