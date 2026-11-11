use std::{io, ptr, slice};

use windows_sys::Win32::{
    Foundation::{LocalFree, BOOL},
    Security::Cryptography::{
        CryptProtectData, CryptUnprotectData, CRYPTPROTECT_UI_FORBIDDEN, CRYPT_INTEGER_BLOB,
    },
};

use super::protected::Protection;

pub(crate) struct Dpapi;

impl Protection for Dpapi {
    fn protect(&self, plain: &[u8]) -> io::Result<Vec<u8>> {
        converted(plain, |input, output| {
            // SAFETY: `input` and `output` point at blobs that outlive the call, and every optional argument may be null.
            unsafe {
                CryptProtectData(
                    input,
                    ptr::null(),
                    ptr::null(),
                    ptr::null(),
                    ptr::null(),
                    CRYPTPROTECT_UI_FORBIDDEN,
                    output,
                )
            }
        })
    }

    fn unprotect(&self, protected: &[u8]) -> io::Result<Vec<u8>> {
        converted(protected, |input, output| {
            // SAFETY: `input` and `output` point at blobs that outlive the call, and every optional argument may be null.
            unsafe {
                CryptUnprotectData(
                    input,
                    ptr::null_mut(),
                    ptr::null(),
                    ptr::null(),
                    ptr::null(),
                    CRYPTPROTECT_UI_FORBIDDEN,
                    output,
                )
            }
        })
    }
}

fn converted(
    bytes: &[u8],
    convert: impl FnOnce(*const CRYPT_INTEGER_BLOB, *mut CRYPT_INTEGER_BLOB) -> BOOL,
) -> io::Result<Vec<u8>> {
    let length =
        u32::try_from(bytes.len()).map_err(|_| io::Error::from(io::ErrorKind::InvalidInput))?;
    let input = CRYPT_INTEGER_BLOB {
        cbData: length,
        pbData: bytes.as_ptr().cast_mut(),
    };
    let mut output = CRYPT_INTEGER_BLOB {
        cbData: 0,
        pbData: ptr::null_mut(),
    };
    if convert(&input, &mut output) == 0 {
        return Err(io::Error::last_os_error());
    }
    if output.pbData.is_null() {
        return Ok(Vec::new());
    }
    // SAFETY: the call succeeded, so `output` describes a buffer of `cbData` bytes that Windows allocated for us.
    let answer = unsafe { slice::from_raw_parts(output.pbData, output.cbData as usize) }.to_vec();
    // SAFETY: the buffer came from Windows through `LocalAlloc`, nothing reads it after this, and it is freed once.
    unsafe { LocalFree(output.pbData.cast()) };
    Ok(answer)
}

#[cfg(test)]
mod tests {
    use std::{fs, sync::Arc};

    use super::*;
    use crate::store::{protected::ProtectedFiles, Form, KeyringStore, TokenStore, Vault};

    #[test]
    fn what_windows_protects_reads_back_and_does_not_show_the_token() {
        let token = "M.C540_BAY.0.U.-".repeat(400);

        let protected = Dpapi.protect(token.as_bytes()).unwrap();

        assert!(!protected
            .windows(16)
            .any(|window| window == b"M.C540_BAY.0.U.-"));
        assert_eq!(Dpapi.unprotect(&protected).unwrap(), token.as_bytes());
    }

    #[test]
    fn bytes_windows_did_not_protect_are_refused() {
        assert!(Dpapi.unprotect(b"copied from another computer").is_err());
        assert!(Dpapi.unprotect(b"").is_err());
    }

    struct CredentialManager {
        service: String,
    }

    impl CredentialManager {
        fn entry(&self, account: &str) -> Arc<dyn TokenStore> {
            Arc::new(KeyringStore {
                service: self.service.clone(),
                account: account.to_owned(),
                form: Form::Password,
            })
        }
    }

    impl Vault for CredentialManager {
        fn microsoft(&self, uuid: &str) -> Arc<dyn TokenStore> {
            self.entry(&format!("microsoft-refresh-token:{uuid}"))
        }

        fn app(&self, uuid: &str) -> Arc<dyn TokenStore> {
            self.entry(&format!("app-refresh-token:{uuid}"))
        }

        fn minecraft(&self, uuid: &str) -> Arc<dyn TokenStore> {
            self.entry(&format!("minecraft-access-token:{uuid}"))
        }

        fn xbox(&self, uuid: &str) -> Arc<dyn TokenStore> {
            self.entry(&format!("xbox-user-token:{uuid}"))
        }

        fn xsts(&self, uuid: &str) -> Arc<dyn TokenStore> {
            self.entry(&format!("xsts-token:{uuid}"))
        }

        fn earlier_microsoft(&self) -> Arc<dyn TokenStore> {
            self.entry("microsoft-refresh-token")
        }

        fn earlier_app(&self) -> Arc<dyn TokenStore> {
            self.entry("app-refresh-token")
        }
    }

    #[test]
    #[ignore = "writes an entry of its own to the Credential Manager of whoever runs it"]
    fn a_token_in_credential_manager_moves_into_a_file_that_takes_any_length() {
        let service = format!("com.createrington.launcher.test-{}", std::process::id());
        let folder =
            std::env::temp_dir().join(format!("launcher-tokens-real-{}", std::process::id()));
        let _ = fs::remove_dir_all(&folder);
        let credential_manager = CredentialManager {
            service: service.clone(),
        };
        let in_credential_manager = credential_manager.microsoft("ffff");
        let short = "M.C540_BAY.0.U.-".repeat(20);
        let long = "M.C540_BAY.0.U.-".repeat(81);
        assert!(long.len() > 1280 && long.len() < 2560);

        in_credential_manager.save(&short).unwrap();
        assert!(
            in_credential_manager.save(&long).is_err(),
            "Credential Manager takes 2560 bytes, and the keyring writes two per character"
        );

        let files = ProtectedFiles::new(folder.clone(), Dpapi, credential_manager);
        let store = files.microsoft("ffff");
        assert_eq!(store.load().unwrap(), Some(short));
        assert_eq!(in_credential_manager.load().unwrap(), None);

        store.save(&long).unwrap();
        assert_eq!(store.load().unwrap(), Some(long));

        store.clear().unwrap();
        assert_eq!(store.load().unwrap(), None);
        let _ = fs::remove_dir_all(&folder);
    }
}
