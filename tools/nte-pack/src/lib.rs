use libdeflater::{CompressionLvl, Compressor};

pub fn deflate(bytes: &[u8]) -> Vec<u8> {
    let mut encoder = Compressor::new(CompressionLvl::best());
    let mut result = vec![0; encoder.deflate_compress_bound(bytes.len())];
    let n = encoder.deflate_compress(bytes, &mut result).unwrap();
    result.truncate(n);
    result
}
