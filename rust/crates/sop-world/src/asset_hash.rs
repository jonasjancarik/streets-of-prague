//! Allocation-free SHA-256 for public canonical asset fingerprints only.
//! Native uses the same pinned ring as the network stack. The portable
//! implementation follows FIPS180-4 §§4.1.2,4.2.2,5.1.1,5.3.3,6.2.
//! Not a general crypto API or a claim of NIST/CAVP module validation.
#[cfg(not(target_arch = "wasm32"))]
pub fn sha256(bytes: &[u8]) -> [u8; 32] {
    ring::digest::digest(&ring::digest::SHA256, bytes)
        .as_ref()
        .try_into()
        .expect("SHA-256 has a fixed 32-byte digest")
}

#[cfg(target_arch = "wasm32")]
pub use portable_sha256 as sha256;

#[cfg(any(test, target_arch = "wasm32"))]
const K: [u32; 64] = [
    0x428a2f98, 0x71374491, 0xb5c0fbcf, 0xe9b5dba5, 0x3956c25b, 0x59f111f1, 0x923f82a4, 0xab1c5ed5,
    0xd807aa98, 0x12835b01, 0x243185be, 0x550c7dc3, 0x72be5d74, 0x80deb1fe, 0x9bdc06a7, 0xc19bf174,
    0xe49b69c1, 0xefbe4786, 0x0fc19dc6, 0x240ca1cc, 0x2de92c6f, 0x4a7484aa, 0x5cb0a9dc, 0x76f988da,
    0x983e5152, 0xa831c66d, 0xb00327c8, 0xbf597fc7, 0xc6e00bf3, 0xd5a79147, 0x06ca6351, 0x14292967,
    0x27b70a85, 0x2e1b2138, 0x4d2c6dfc, 0x53380d13, 0x650a7354, 0x766a0abb, 0x81c2c92e, 0x92722c85,
    0xa2bfe8a1, 0xa81a664b, 0xc24b8b70, 0xc76c51a3, 0xd192e819, 0xd6990624, 0xf40e3585, 0x106aa070,
    0x19a4c116, 0x1e376c08, 0x2748774c, 0x34b0bcb5, 0x391c0cb3, 0x4ed8aa4a, 0x5b9cca4f, 0x682e6ff3,
    0x748f82ee, 0x78a5636f, 0x84c87814, 0x8cc70208, 0x90befffa, 0xa4506ceb, 0xbef9a3f7, 0xc67178f2,
];
#[cfg(any(test, target_arch = "wasm32"))]
pub fn portable_sha256(bytes: &[u8]) -> [u8; 32] {
    // All callers cap public asset sizes far below the FIPS2^64-bit domain.
    let mut state = [
        0x6a09e667, 0xbb67ae85, 0x3c6ef372, 0xa54ff53a, 0x510e527f, 0x9b05688c, 0x1f83d9ab,
        0x5be0cd19,
    ];
    let (blocks, tail) = bytes.as_chunks::<64>();
    for block in blocks {
        compress(&mut state, block);
    }
    let mut final_blocks = [0u8; 128];
    final_blocks[..tail.len()].copy_from_slice(tail);
    final_blocks[tail.len()] = 0x80;
    let length = if tail.len() < 56 { 64 } else { 128 };
    final_blocks[length - 8..length].copy_from_slice(&((bytes.len() as u64) * 8).to_be_bytes());
    for block in final_blocks[..length].as_chunks::<64>().0 {
        compress(&mut state, block);
    }
    let mut result = [0; 32];
    for (value, output) in state.iter().zip(result.as_chunks_mut::<4>().0) {
        *output = value.to_be_bytes();
    }
    result
}
#[cfg(any(test, target_arch = "wasm32"))]
fn compress(state: &mut [u32; 8], block: &[u8; 64]) {
    let mut w = [0u32; 64];
    for (i, word) in block.as_chunks::<4>().0.iter().enumerate() {
        w[i] = u32::from_be_bytes(*word);
    }
    for i in 16..64 {
        let x = w[i - 15];
        let y = w[i - 2];
        let s0 = x.rotate_right(7) ^ x.rotate_right(18) ^ (x >> 3);
        let s1 = y.rotate_right(17) ^ y.rotate_right(19) ^ (y >> 10);
        w[i] = w[i - 16]
            .wrapping_add(s0)
            .wrapping_add(w[i - 7])
            .wrapping_add(s1);
    }
    let [mut a, mut b, mut c, mut d, mut e, mut f, mut g, mut h] = *state;
    for i in 0..64 {
        let s1 = e.rotate_right(6) ^ e.rotate_right(11) ^ e.rotate_right(25);
        let ch = (e & f) ^ (!e & g);
        let t1 = h
            .wrapping_add(s1)
            .wrapping_add(ch)
            .wrapping_add(K[i])
            .wrapping_add(w[i]);
        let s0 = a.rotate_right(2) ^ a.rotate_right(13) ^ a.rotate_right(22);
        let maj = (a & b) ^ (a & c) ^ (b & c);
        let t2 = s0.wrapping_add(maj);
        h = g;
        g = f;
        f = e;
        e = d.wrapping_add(t1);
        d = c;
        c = b;
        b = a;
        a = t1.wrapping_add(t2);
    }
    for (acc, value) in state.iter_mut().zip([a, b, c, d, e, f, g, h]) {
        *acc = acc.wrapping_add(value);
    }
}
pub const fn digest(hex: &[u8; 64]) -> [u8; 32] {
    const fn nibble(c: u8) -> u8 {
        match c {
            b'0'..=b'9' => c - b'0',
            b'a'..=b'f' => c - b'a' + 10,
            _ => panic!("invalid static canonical digest"),
        }
    }
    let mut result = [0; 32];
    let mut i = 0;
    while i < 32 {
        result[i] = (nibble(hex[i * 2]) << 4) | nibble(hex[i * 2 + 1]);
        i += 1;
    }
    result
}
#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::Value;
    #[test]
    fn actual_nist_byte_vectors_and_node_padding_corpus_match() {
        let f: Value = serde_json::from_slice(
            &crate::unpack(include_bytes!(
                "../../../tests/fixtures/canonical-sha256.json.gz"
            ))
            .unwrap(),
        )
        .unwrap();
        for c in f["vectors"].as_array().unwrap() {
            let msg = c["msg"].as_str().unwrap();
            let bytes = (0..msg.len())
                .step_by(2)
                .map(|i| u8::from_str_radix(&msg[i..i + 2], 16).unwrap())
                .collect::<Vec<_>>();
            let expected: [u8; 64] = c["md"].as_str().unwrap().as_bytes().try_into().unwrap();
            assert_eq!(portable_sha256(&bytes), digest(&expected));
            assert_eq!(sha256(&bytes), digest(&expected));
        }
        assert_eq!(f["nist_count"], 129);
    }
}
