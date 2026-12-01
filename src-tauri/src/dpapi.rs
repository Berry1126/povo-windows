use base64::{engine::general_purpose::STANDARD as BASE64, Engine as _};
use thiserror::Error;

#[derive(Debug, Error)]
pub enum DpapiError {
    #[error("DPAPI protection failed (Win32 error {0})")]
    ProtectFailed(u32),
    #[error("DPAPI unprotection failed (Win32 error {0})")]
    UnprotectFailed(u32),
    #[error("Invalid base64 ciphertext: {0}")]
    Base64(#[from] base64::DecodeError),
    #[error("Decrypted bytes are not valid UTF-8: {0}")]
    Utf8(#[from] std::string::FromUtf8Error),
}

#[cfg(windows)]
pub fn protect_string(plaintext: &str) -> Result<String, DpapiError> {
    if plaintext.is_empty() {
        return Ok(String::new());
    }
    use std::ptr;
    use windows_sys::Win32::Foundation::{GetLastError, LocalFree};
    use windows_sys::Win32::Security::Cryptography::{
        CryptProtectData, CRYPTPROTECT_UI_FORBIDDEN, CRYPT_INTEGER_BLOB,
    };

    let mut in_bytes = plaintext.as_bytes().to_vec();
    let in_blob = CRYPT_INTEGER_BLOB {
        cbData: in_bytes.len() as u32,
        pbData: in_bytes.as_mut_ptr(),
    };
    let mut out_blob = CRYPT_INTEGER_BLOB {
        cbData: 0,
        pbData: ptr::null_mut(),
    };

    let ok = unsafe {
        CryptProtectData(
            &in_blob,
            ptr::null(),
            ptr::null(),
            ptr::null_mut(),
            ptr::null(),
            CRYPTPROTECT_UI_FORBIDDEN,
            &mut out_blob,
        )
    };

    if ok == 0 {
        let err = unsafe { GetLastError() };
        return Err(DpapiError::ProtectFailed(err));
    }

    let encrypted = unsafe {
        let slice = std::slice::from_raw_parts(out_blob.pbData, out_blob.cbData as usize);
        let vec = slice.to_vec();
        LocalFree(out_blob.pbData as _);
        vec
    };

    Ok(BASE64.encode(encrypted))
}

#[cfg(windows)]
pub fn unprotect_string(ciphertext_b64: &str) -> Result<String, DpapiError> {
    if ciphertext_b64.is_empty() {
        return Ok(String::new());
    }
    use std::ptr;
    use windows_sys::Win32::Foundation::{GetLastError, LocalFree};
    use windows_sys::Win32::Security::Cryptography::{
        CryptUnprotectData, CRYPTPROTECT_UI_FORBIDDEN, CRYPT_INTEGER_BLOB,
    };

    let mut cipher_bytes = BASE64.decode(ciphertext_b64)?;
    if cipher_bytes.is_empty() {
        return Ok(String::new());
    }
    let in_blob = CRYPT_INTEGER_BLOB {
        cbData: cipher_bytes.len() as u32,
        pbData: cipher_bytes.as_mut_ptr(),
    };
    let mut out_blob = CRYPT_INTEGER_BLOB {
        cbData: 0,
        pbData: ptr::null_mut(),
    };

    let ok = unsafe {
        CryptUnprotectData(
            &in_blob,
            ptr::null_mut(),
            ptr::null(),
            ptr::null_mut(),
            ptr::null(),
            CRYPTPROTECT_UI_FORBIDDEN,
            &mut out_blob,
        )
    };

    if ok == 0 {
        let err = unsafe { GetLastError() };
        return Err(DpapiError::UnprotectFailed(err));
    }

    let plain = unsafe {
        let slice = std::slice::from_raw_parts(out_blob.pbData, out_blob.cbData as usize);
        let vec = slice.to_vec();
        LocalFree(out_blob.pbData as _);
        vec
    };

    Ok(String::from_utf8(plain)?)
}

#[cfg(not(windows))]
pub fn protect_string(plaintext: &str) -> Result<String, DpapiError> {
    Ok(BASE64.encode(plaintext.as_bytes()))
}

#[cfg(not(windows))]
pub fn unprotect_string(ciphertext_b64: &str) -> Result<String, DpapiError> {
    let bytes = BASE64.decode(ciphertext_b64)?;
    Ok(String::from_utf8(bytes)?)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn dpapi_round_trip() {
        let secret = "sample-auth-token-payload-123456";
        let encrypted = protect_string(secret).expect("protect");
        assert_ne!(encrypted, secret);
        let decrypted = unprotect_string(&encrypted).expect("unprotect");
        assert_eq!(decrypted, secret);
    }

    #[test]
    fn dpapi_empty_string_round_trip() {
        let encrypted = protect_string("").expect("protect empty");
        let decrypted = unprotect_string(&encrypted).expect("unprotect empty");
        assert_eq!(decrypted, "");
    }
}
