use std::{
    fmt,
    fs::File,
    io::{self, Read, Seek, SeekFrom},
    path::Path,
    str::FromStr,
};

use serde::{Deserialize, Serialize};
use sha1::Digest;

/// A SHA-1 digest, the hash Mojang and CurseForge publish for their files. Written as 40 hex characters.
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(try_from = "String", into = "String")]
pub struct Sha1([u8; 20]);

#[derive(Debug, PartialEq, Eq, thiserror::Error)]
#[error("not a SHA-1 hash")]
pub struct InvalidSha1;

impl Sha1 {
    pub fn of(bytes: &[u8]) -> Self {
        Self(sha1::Sha1::digest(bytes).into())
    }

    pub async fn of_file(path: &Path) -> io::Result<Self> {
        let path = path.to_owned();
        tokio::task::spawn_blocking(move || Self::read(&path))
            .await
            .map_err(io::Error::other)?
    }

    /// Like `of_file`, for code that already runs off the async runtime.
    pub(crate) fn read(path: &Path) -> io::Result<Self> {
        let mut file = File::open(path)?;
        let mut hasher = sha1::Sha1::new();
        io::copy(&mut file, &mut hasher)?;
        Ok(Self::from(hasher))
    }
}

/// The SHA-1 and the CurseForge fingerprint of a file, streamed through a small buffer: a first pass hashes for SHA-1 and counts the bytes the fingerprint hashes, a second pass computes it. For code that already runs off the async runtime.
pub(crate) fn hashes_of(path: &Path) -> io::Result<(Sha1, u32)> {
    let mut file = File::open(path)?;
    let mut buffer = vec![0u8; STREAM_BUFFER];
    let mut sha1 = sha1::Sha1::new();
    let mut counted: u64 = 0;
    loop {
        let read = file.read(&mut buffer)?;
        if read == 0 {
            break;
        }
        sha1.update(&buffer[..read]);
        counted += buffer[..read]
            .iter()
            .filter(|byte| !is_fingerprint_whitespace(**byte))
            .count() as u64;
    }
    file.seek(SeekFrom::Start(0))?;
    let mut fingerprint = Murmur2::new(FINGERPRINT_SEED, counted);
    loop {
        let read = file.read(&mut buffer)?;
        if read == 0 {
            break;
        }
        fingerprint.update(&buffer[..read]);
    }
    Ok((Sha1::from(sha1), fingerprint.finish()))
}

const STREAM_BUFFER: usize = 64 * 1024;
const FINGERPRINT_SEED: u32 = 1;

fn is_fingerprint_whitespace(byte: u8) -> bool {
    matches!(byte, 9 | 10 | 13 | 32)
}

/// CurseForge's fingerprint of a file: MurmurHash2 (32 bit, seed 1) of its bytes with every whitespace byte (tab, newline, carriage return, space) left out.
pub fn curseforge_fingerprint(bytes: &[u8]) -> u32 {
    let counted = bytes
        .iter()
        .filter(|byte| !is_fingerprint_whitespace(**byte))
        .count() as u64;
    let mut hasher = Murmur2::new(FINGERPRINT_SEED, counted);
    hasher.update(bytes);
    hasher.finish()
}

/// MurmurHash2, 32 bit, fed in pieces. It needs the number of bytes it will hash up front, since the length goes into the seed. Whitespace bytes are skipped as they come.
struct Murmur2 {
    hash: u32,
    tail: [u8; 4],
    tail_len: usize,
}

impl Murmur2 {
    const M: u32 = 0x5bd1_e995;
    const R: u32 = 24;

    fn new(seed: u32, length: u64) -> Self {
        Self {
            hash: seed ^ u32::try_from(length).unwrap_or(u32::MAX),
            tail: [0; 4],
            tail_len: 0,
        }
    }

    fn update(&mut self, bytes: &[u8]) {
        for byte in bytes {
            if is_fingerprint_whitespace(*byte) {
                continue;
            }
            self.tail[self.tail_len] = *byte;
            self.tail_len += 1;
            if self.tail_len == 4 {
                let mut k = u32::from_le_bytes(self.tail);
                k = k.wrapping_mul(Self::M);
                k ^= k >> Self::R;
                k = k.wrapping_mul(Self::M);
                self.hash = self.hash.wrapping_mul(Self::M);
                self.hash ^= k;
                self.tail_len = 0;
            }
        }
    }

    fn finish(mut self) -> u32 {
        if self.tail_len > 0 {
            for (index, byte) in self.tail[..self.tail_len].iter().enumerate() {
                self.hash ^= u32::from(*byte) << (8 * index);
            }
            self.hash = self.hash.wrapping_mul(Self::M);
        }
        self.hash ^= self.hash >> 13;
        self.hash = self.hash.wrapping_mul(Self::M);
        self.hash ^= self.hash >> 15;
        self.hash
    }
}

impl From<sha1::Sha1> for Sha1 {
    fn from(hasher: sha1::Sha1) -> Self {
        Self(hasher.finalize().into())
    }
}

impl FromStr for Sha1 {
    type Err = InvalidSha1;

    fn from_str(text: &str) -> Result<Self, Self::Err> {
        if text.len() != 40 || !text.bytes().all(|byte| byte.is_ascii_hexdigit()) {
            return Err(InvalidSha1);
        }
        let mut bytes = [0u8; 20];
        for (index, byte) in bytes.iter_mut().enumerate() {
            *byte =
                u8::from_str_radix(&text[index * 2..index * 2 + 2], 16).map_err(|_| InvalidSha1)?;
        }
        Ok(Self(bytes))
    }
}

impl TryFrom<String> for Sha1 {
    type Error = InvalidSha1;

    fn try_from(text: String) -> Result<Self, Self::Error> {
        text.parse()
    }
}

impl From<Sha1> for String {
    fn from(hash: Sha1) -> Self {
        hash.to_string()
    }
}

impl fmt::Display for Sha1 {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        for byte in self.0 {
            write!(formatter, "{byte:02x}")?;
        }
        Ok(())
    }
}

impl fmt::Debug for Sha1 {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(formatter, "Sha1({self})")
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::testing::scratch_dir;

    const ABC: &str = "a9993e364706816aba3e25717850c26c9cd0d89d";

    #[test]
    fn hash_of_bytes_reads_as_the_published_hex() {
        assert_eq!(Sha1::of(b"abc").to_string(), ABC);
        assert_eq!(ABC.parse::<Sha1>().unwrap(), Sha1::of(b"abc"));
        assert_eq!(
            ABC.to_uppercase().parse::<Sha1>().unwrap(),
            Sha1::of(b"abc")
        );
    }

    #[test]
    fn text_that_is_not_a_hash_is_refused() {
        assert_eq!("".parse::<Sha1>(), Err(InvalidSha1));
        assert_eq!(ABC[..39].parse::<Sha1>(), Err(InvalidSha1));
        assert_eq!(format!("{ABC}00").parse::<Sha1>(), Err(InvalidSha1));
        assert_eq!(ABC.replace('a', "g").parse::<Sha1>(), Err(InvalidSha1));
        assert_eq!(ABC.replace("a9", "+9").parse::<Sha1>(), Err(InvalidSha1));
        assert_eq!("é".repeat(20).parse::<Sha1>(), Err(InvalidSha1));
    }

    #[test]
    fn hash_travels_through_json_as_hex() {
        let json = serde_json::to_string(&Sha1::of(b"abc")).unwrap();
        assert_eq!(json, format!("\"{ABC}\""));
        assert_eq!(
            serde_json::from_str::<Sha1>(&json).unwrap(),
            Sha1::of(b"abc")
        );
        assert!(serde_json::from_str::<Sha1>("\"abc\"").is_err());
    }

    #[tokio::test]
    async fn hash_of_a_file_matches_the_hash_of_its_bytes() {
        let dir = scratch_dir("hash-file");
        let path = dir.join("abc.txt");
        std::fs::write(&path, b"abc").unwrap();

        assert_eq!(Sha1::of_file(&path).await.unwrap(), Sha1::of(b"abc"));
        assert!(Sha1::of_file(&dir.join("missing")).await.is_err());
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn fingerprint_is_murmur2_with_seed_one_over_the_bytes_without_whitespace() {
        assert_eq!(
            Murmur2::new(0, 0).finish(),
            0,
            "MurmurHash2 of nothing with seed 0"
        );
        assert_eq!(curseforge_fingerprint(b""), 0x5bd1_5e36);
        assert_eq!(
            curseforge_fingerprint(b" \t\r\n"),
            curseforge_fingerprint(b""),
            "whitespace alone is nothing"
        );
        assert_eq!(
            curseforge_fingerprint(b"a b\nc\td\re"),
            curseforge_fingerprint(b"abcde")
        );
        let distinct: std::collections::HashSet<u32> = [
            &b"a"[..],
            b"ab",
            b"abc",
            b"abcd",
            b"abcde",
            b"abcdefgh",
            b"abcdefghi",
        ]
        .into_iter()
        .map(curseforge_fingerprint)
        .collect();
        assert_eq!(distinct.len(), 7, "every tail length hashes apart");
        let whole = curseforge_fingerprint(b"abcdefghijk lmnop");
        let mut pieces = Murmur2::new(FINGERPRINT_SEED, 16);
        pieces.update(b"ab");
        pieces.update(b"cdefg");
        pieces.update(b"hijk l");
        pieces.update(b"mnop");
        assert_eq!(pieces.finish(), whole, "fed in pieces it hashes the same");
    }

    #[test]
    fn hashes_of_a_file_are_streamed_and_match_the_hashes_of_its_bytes() {
        let dir = scratch_dir("hash-both");
        let path = dir.join("a b.jar");
        std::fs::write(&path, b"a b").unwrap();
        let big: Vec<u8> = (0..(STREAM_BUFFER * 3 + 7))
            .map(|index| (index % 251) as u8)
            .collect();
        let big_path = dir.join("big.zip");
        std::fs::write(&big_path, &big).unwrap();

        let (sha1, fingerprint) = hashes_of(&path).unwrap();
        let (big_sha1, big_fingerprint) = hashes_of(&big_path).unwrap();

        assert_eq!(sha1, Sha1::of(b"a b"));
        assert_eq!(fingerprint, curseforge_fingerprint(b"ab"));
        assert_eq!(big_sha1, Sha1::of(&big));
        assert_eq!(big_fingerprint, curseforge_fingerprint(&big));
        assert!(hashes_of(&dir.join("missing")).is_err());
        let _ = std::fs::remove_dir_all(&dir);
    }
}
