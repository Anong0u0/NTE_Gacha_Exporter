// DEFLATE can refer back at most 32 KiB. Keep functions sharing code close
// enough to reuse bytes, leaving relocation and unwind information to LLD.
const WINDOW: usize = 32 * 1024;
const HASH_BITS: u32 = 20;
const MAX_FANOUT: usize = 128;

#[derive(Default)]
struct Sequence {
    functions: Vec<usize>,
    in_window: i32,
}

pub(super) fn arrange(code: &[(&str, &[u8])]) -> Vec<usize> {
    let mut index: Vec<_> = (0..1 << HASH_BITS).map(|_| Sequence::default()).collect();
    let mut keys = Vec::with_capacity(code.len());
    let mut scale = Vec::with_capacity(code.len());
    for (id, (_, bytes)) in code.iter().enumerate() {
        let mut unique = Vec::new();
        for chunk in bytes.windows(4) {
            let word = u32::from_le_bytes(chunk.try_into().unwrap());
            let key = word.wrapping_mul(0x9e37_79b9) >> (32 - HASH_BITS);
            let users = &mut index[key as usize].functions;
            if users.len() <= MAX_FANOUT && users.last() != Some(&id) {
                users.push(id);
                unique.push(key);
            }
        }
        keys.push(unique);
        // Discount large functions without letting tiny thunks dominate.
        scale.push((bytes.len() as f32 + 16.0).powf(-0.7));
    }

    let mut update = |id: usize, delta: i32, scores: &mut [i32]| {
        for &key in &keys[id] {
            let seq = &mut index[key as usize];
            // Ubiquitous sequences don't distinguish related functions.
            if seq.functions.len() > MAX_FANOUT {
                continue;
            }
            let was_empty = seq.in_window == 0;
            seq.in_window += delta;
            if was_empty != (seq.in_window == 0) {
                for &user in &seq.functions {
                    scores[user] += delta;
                }
            }
        }
    };

    let mut scores = vec![0; code.len()];
    let mut remaining: Vec<_> = (0..code.len()).collect();
    let mut order = Vec::with_capacity(code.len());
    let (mut start, mut size) = (0, 0);
    while !remaining.is_empty() {
        let mut best = 0;
        let mut high = 0.0;
        for (i, &id) in remaining.iter().enumerate() {
            let score = scores[id] as f32 * scale[id];
            if score > high {
                best = i;
                high = score;
            }
        }
        let id = remaining.remove(best);
        order.push(id);
        size += code[id].1.len();
        update(id, 1, &mut scores);
        while size > WINDOW && start + 1 < order.len() {
            let old = order[start];
            size -= code[old].1.len();
            update(old, -1, &mut scores);
            start += 1;
        }
    }
    order
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn nearby_matches_expire_after_one_deflate_window() {
        let mut first: Vec<_> = (0..=255).collect();
        let mut large = first.clone();
        first.extend_from_slice(b"join");
        large.resize(WINDOW, 0);
        let code: [(&str, &[u8]); 4] = [
            ("first", &first),
            ("unrelated", b"test"),
            ("matches_only_first", b"join"),
            ("matches_first", &large),
        ];
        assert_eq!(arrange(&code), [0, 3, 1, 2]);
    }
}
