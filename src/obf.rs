pub fn xor_decode(enc: &[u8], key: u8) -> String {
    let bytes: Vec<u8> = enc
        .iter()
        .enumerate()
        .map(|(i, b)| b ^ key.wrapping_add(i as u8))
        .collect();
    String::from_utf8_lossy(&bytes).into_owned()
}

#[macro_export]
macro_rules! obf {
    ($s:expr) => {{
        const RAW: &[u8] = $s.as_bytes();
        const KEY: u8 = 0x5A;
        const LEN: usize = RAW.len();
        const ENC: [u8; LEN] = {
            let mut out = [0u8; LEN];
            let mut i = 0;
            while i < LEN {
                out[i] = RAW[i] ^ KEY.wrapping_add(i as u8);
                i += 1;
            }
            out
        };
        $crate::obf::xor_decode(&ENC, KEY)
    }};
}
