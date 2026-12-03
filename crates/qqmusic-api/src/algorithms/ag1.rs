//! Web `ag-1` CGI envelope encryption / decryption.
//!
//! Used by `https://u6.y.qq.com/cgi-bin/musics.fcg?encoding=ag-1` endpoints
//! (such as `Concern.ConcernSystemServer`).
//!
//! - Request body: AES-128-GCM encrypted with a fixed 16-byte protocol key and
//!   a random 12-byte nonce, formatted as `base64(nonce || ciphertext || tag)`.
//! - Response body: XORed byte-for-byte with a repeating 21-byte mask to yield
//!   the standard UTF-8 JSON CGI envelope.

use aes::Aes128;
use aes::cipher::{BlockCipherEncrypt, KeyInit};
use base64::Engine as _;
use base64::engine::general_purpose::STANDARD;

/// Published 16-byte AES-128-GCM key for QQ Music Web `ag-1` requests.
pub const AG1_KEY: [u8; 16] = [189, 48, 95, 16, 208, 255, 116, 182, 239, 84, 218, 184, 53, 181, 225, 207];

/// Published 21-byte repeating XOR mask for QQ Music Web `ag-1` responses.
pub const AG1_RESPONSE_MASK: [u8; 21] =
    [122, 63, 140, 29, 94, 155, 47, 10, 108, 77, 126, 139, 31, 58, 92, 157, 14, 43, 111, 74, 129];

/// GCM reduction polynomial constant `R = 0xe1 || 0^120` (NIST SP 800-38D).
const GHASH_R: u128 = 0xe100_0000_0000_0000_0000_0000_0000_0000;

/// Multiply two elements in GF(2^128) using the GCM bit convention.
fn gf128_mul(x: u128, y: u128) -> u128 {
    let mut z = 0u128;
    let mut v = y;
    for i in (0..128).rev() {
        if (x >> i) & 1 != 0 {
            z ^= v;
        }
        let lsb = v & 1;
        v >>= 1;
        if lsb != 0 {
            v ^= GHASH_R;
        }
    }
    z
}

fn ghash_update(mut state: u128, h: u128, data: &[u8]) -> u128 {
    for chunk in data.chunks(16) {
        let mut block = [0u8; 16];
        block[..chunk.len()].copy_from_slice(chunk);
        state = gf128_mul(state ^ u128::from_be_bytes(block), h);
    }
    state
}

fn ghash(h: u128, aad: &[u8], ciphertext: &[u8]) -> [u8; 16] {
    let mut y = 0u128;
    y = ghash_update(y, h, aad);
    y = ghash_update(y, h, ciphertext);
    let aad_bits = (aad.len() as u64).wrapping_mul(8);
    let ct_bits = (ciphertext.len() as u64).wrapping_mul(8);
    let len_block = (u128::from(aad_bits) << 64) | u128::from(ct_bits);
    y = gf128_mul(y ^ len_block, h);
    y.to_be_bytes()
}

fn aes_block(cipher: &Aes128, input: [u8; 16]) -> [u8; 16] {
    let mut block = input.into();
    cipher.encrypt_block(&mut block);
    block.into()
}

fn j0_block(nonce: &[u8; 12]) -> [u8; 16] {
    let mut j0 = [0u8; 16];
    j0[..12].copy_from_slice(nonce);
    j0[15] = 1;
    j0
}

fn inc32(counter: &mut [u8; 16]) {
    let n = u32::from_be_bytes([counter[12], counter[13], counter[14], counter[15]]).wrapping_add(1);
    counter[12..16].copy_from_slice(&n.to_be_bytes());
}

fn gctr(cipher: &Aes128, icb: [u8; 16], input: &[u8]) -> Vec<u8> {
    let mut out = Vec::with_capacity(input.len());
    let mut cb = icb;
    for chunk in input.chunks(16) {
        let keystream = aes_block(cipher, cb);
        for (b, k) in chunk.iter().zip(keystream.iter()) {
            out.push(b ^ k);
        }
        inc32(&mut cb);
    }
    out
}

/// Pure-Rust AES-128-GCM encryption returning `nonce(12) || ciphertext || tag(16)`.
pub fn aes_128_gcm_encrypt_with_nonce(key: &[u8; 16], nonce: &[u8; 12], aad: &[u8], plaintext: &[u8]) -> Vec<u8> {
    let cipher = Aes128::new(key.into());
    let h = u128::from_be_bytes(aes_block(&cipher, [0u8; 16]));

    let j0 = j0_block(nonce);
    let mut icb = j0;
    inc32(&mut icb);
    let ciphertext = gctr(&cipher, icb, plaintext);

    let s = ghash(h, aad, &ciphertext);
    let tag_mask = aes_block(&cipher, j0);
    let mut tag = [0u8; 16];
    for i in 0..16 {
        tag[i] = s[i] ^ tag_mask[i];
    }

    let mut combined = Vec::with_capacity(12 + ciphertext.len() + 16);
    combined.extend_from_slice(nonce);
    combined.extend_from_slice(&ciphertext);
    combined.extend_from_slice(&tag);
    combined
}

/// Pure-Rust AES-128-GCM decryption of a `nonce(12) || ciphertext || tag(16)` buffer.
///
/// Returns `None` if the buffer is too short or the authentication tag fails.
pub fn aes_128_gcm_decrypt(key: &[u8; 16], aad: &[u8], combined: &[u8]) -> Option<Vec<u8>> {
    if combined.len() < 28 {
        return None;
    }
    let nonce: [u8; 12] = combined[..12].try_into().ok()?;
    let ciphertext = &combined[12..combined.len() - 16];
    let tag = &combined[combined.len() - 16..];

    let cipher = Aes128::new(key.into());
    let h = u128::from_be_bytes(aes_block(&cipher, [0u8; 16]));

    let j0 = j0_block(&nonce);
    let s = ghash(h, aad, ciphertext);
    let tag_mask = aes_block(&cipher, j0);

    // Constant-time tag comparison.
    let mut diff = 0u8;
    for i in 0..16 {
        diff |= (s[i] ^ tag_mask[i]) ^ tag[i];
    }
    if diff != 0 {
        return None;
    }

    let mut icb = j0;
    inc32(&mut icb);
    Some(gctr(&cipher, icb, ciphertext))
}

/// Encrypt a plaintext CGI JSON body into the Base64 `ag-1` request payload.
pub fn ag1_encrypt(plaintext: &[u8]) -> Vec<u8> {
    let nonce: [u8; 12] = rand::random();
    ag1_encrypt_with_nonce(plaintext, &nonce)
}

/// Deterministic variant of [`ag1_encrypt`] taking an explicit 12-byte nonce.
pub fn ag1_encrypt_with_nonce(plaintext: &[u8], nonce: &[u8; 12]) -> Vec<u8> {
    let combined = aes_128_gcm_encrypt_with_nonce(&AG1_KEY, nonce, &[], plaintext);
    STANDARD.encode(combined).into_bytes()
}

/// Decrypt a Base64 `ag-1` request payload back to its plaintext JSON bytes.
pub fn ag1_decrypt_request(encoded: &[u8]) -> Option<Vec<u8>> {
    let combined = STANDARD.decode(encoded).ok()?;
    aes_128_gcm_decrypt(&AG1_KEY, &[], &combined)
}

/// Decode a Web `ag-1` response body using the repeating 21-byte XOR mask.
///
/// The same XOR transform also encodes plaintext JSON into a mock `ag-1` response.
pub fn ag1_xor_response(bytes: &[u8]) -> Vec<u8> {
    bytes.iter().enumerate().map(|(i, b)| b ^ AG1_RESPONSE_MASK[i % AG1_RESPONSE_MASK.len()]).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn hex_bytes(s: &str) -> Vec<u8> {
        hex::decode(s).unwrap()
    }

    fn hex_arr<const N: usize>(s: &str) -> [u8; N] {
        hex_bytes(s).try_into().unwrap()
    }

    #[test]
    fn nist_sp800_38d_aes128_gcm_vectors() {
        // Test Case 1: empty plaintext, empty AAD
        let key: [u8; 16] = hex_arr("00000000000000000000000000000000");
        let iv: [u8; 12] = hex_arr("000000000000000000000000");
        let combined = aes_128_gcm_encrypt_with_nonce(&key, &iv, &[], &[]);
        assert_eq!(&combined[..12], &iv);
        assert_eq!(&combined[12..], &hex_bytes("58e2fccefa7e3061367f1d57a4e7455a")[..]);
        assert_eq!(aes_128_gcm_decrypt(&key, &[], &combined).unwrap(), Vec::<u8>::new());

        // Test Case 2: 16-byte all-zero plaintext, empty AAD
        let pt = hex_bytes("00000000000000000000000000000000");
        let combined = aes_128_gcm_encrypt_with_nonce(&key, &iv, &[], &pt);
        assert_eq!(&combined[12..28], &hex_bytes("0388dace60b6a392f328c2b971b2fe78")[..]);
        assert_eq!(&combined[28..], &hex_bytes("ab6e47d42cec13bdf53a67b21257bddf")[..]);
        assert_eq!(aes_128_gcm_decrypt(&key, &[], &combined).unwrap(), pt);

        // Test Case 3: 64-byte plaintext, empty AAD
        let key: [u8; 16] = hex_arr("feffe9928665731c6d6a8f9467308308");
        let iv: [u8; 12] = hex_arr("cafebabefacedbaddecaf888");
        let pt = hex_bytes(
            "d9313225f88406e5a55909c5aff5269a\
             86a7a9531534f7da2e4c303d8a318a72\
             1c3c0c95956809532fcf0e2449a6b525\
             b16aedf5aa0de657ba637b391aafd255",
        );
        let expected_ct = hex_bytes(
            "42831ec2217774244b7221b784d0d49c\
             e3aa212f2c02a4e035c17e2329aca12e\
             21d514b25466931c7d8f6a5aac84aa05\
             1ba30b396a0aac973d58e091473f5985",
        );
        let expected_tag = hex_bytes("4d5c2af327cd64a62cf35abd2ba6fab4");
        let combined = aes_128_gcm_encrypt_with_nonce(&key, &iv, &[], &pt);
        assert_eq!(&combined[12..12 + pt.len()], &expected_ct[..]);
        assert_eq!(&combined[12 + pt.len()..], &expected_tag[..]);
        assert_eq!(aes_128_gcm_decrypt(&key, &[], &combined).unwrap(), pt);

        // Test Case 4: 60-byte (non-block-aligned) plaintext + 20-byte AAD
        let pt4 = hex_bytes(
            "d9313225f88406e5a55909c5aff5269a\
             86a7a9531534f7da2e4c303d8a318a72\
             1c3c0c95956809532fcf0e2449a6b525\
             b16aedf5aa0de657ba637b39",
        );
        let aad4 = hex_bytes("feedfacedeadbeeffeedfacedeadbeefabaddad2");
        let expected_ct4 = hex_bytes(
            "42831ec2217774244b7221b784d0d49c\
             e3aa212f2c02a4e035c17e2329aca12e\
             21d514b25466931c7d8f6a5aac84aa05\
             1ba30b396a0aac973d58e091",
        );
        let expected_tag4 = hex_bytes("5bc94fbc3221a5db94fae95ae7121a47");
        let combined4 = aes_128_gcm_encrypt_with_nonce(&key, &iv, &aad4, &pt4);
        assert_eq!(&combined4[12..12 + pt4.len()], &expected_ct4[..]);
        assert_eq!(&combined4[12 + pt4.len()..], &expected_tag4[..]);
        assert_eq!(aes_128_gcm_decrypt(&key, &aad4, &combined4).unwrap(), pt4);

        // Tampered tag or ciphertext must fail authentication.
        let mut tampered = combined4.clone();
        *tampered.last_mut().unwrap() ^= 1;
        assert!(aes_128_gcm_decrypt(&key, &aad4, &tampered).is_none());
        assert!(aes_128_gcm_decrypt(&key, &[], &combined4).is_none());
        assert!(aes_128_gcm_decrypt(&key, &[], &[0u8; 27]).is_none());
    }

    #[test]
    fn ag1_roundtrip_and_xor_involution() {
        let payload = br#"{"comm":{"ct":24,"cv":4747474},"req_0":{"module":"Concern.ConcernSystemServer"}}"#;
        let encoded = ag1_encrypt(payload);
        assert_eq!(ag1_decrypt_request(&encoded).unwrap(), payload);

        let response = br#"{"code":0,"req_0":{"code":0,"data":{"map_singer_status":{"0025NhlN2yWrP4":true}}}}"#;
        let masked = ag1_xor_response(response);
        assert_ne!(masked, response);
        assert_eq!(ag1_xor_response(&masked), response);
    }
}
