use std::{fmt, fs::File, io, path::Path, str::FromStr};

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
}
