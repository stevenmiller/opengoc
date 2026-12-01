// SPDX-License-Identifier: GPL-3.0-or-later
//! Packer: the inverse of `pack::unpack`, matching the original's output byte for byte (docs/formats/save_write.md).
//! Save-file driver `0x42CA70`: RLE encoder `0x42D000`, Huffman tree builder `0x42CDE0`, bit writer `0x42CCD0`.

use crate::{Error, Result};

/// Stage 2 encoder (`0x42D000`): two or more equal bytes become a run (at most 126), everything else literals
/// (at most 125 per code). A literal stops before the first pair of equal neighbours.
pub fn rle(d: &[u8]) -> Vec<u8> {
    let mut o = Vec::with_capacity(d.len());
    let n = d.len();
    let mut i = 0;
    while i < n {
        if i + 1 < n && d[i] == d[i + 1] {
            let mut j = i;
            while j < n && d[j] == d[i] && j - i < 126 {
                j += 1;
            }
            o.push(((j - i) as u8).wrapping_neg());
            o.push(d[i]);
            i = j;
        } else {
            let mut j = i;
            while j < n && j - i < 125 && !(j + 1 < n && d[j] == d[j + 1]) {
                j += 1;
            }
            o.push((j - i) as u8);
            o.extend_from_slice(&d[i..j]);
            i = j;
        }
    }
    o
}

enum Node {
    Leaf(u8),
    Inner(usize, usize),
}

/// Huffman tree exactly as `0x42CDE0` builds it: a table of 257 slots (slot b = leaf for byte b). Each round scans
/// the slots in order for the smallest count `a` (first on ties) and the second smallest `b` (first strictly
/// smaller); the merged node (left = a, right = b) goes into the first empty slot, found before a and b are cleared.
/// Returns the arena and the root index; `None` if fewer than two distinct bytes (the original fails then too).
fn build_tree(data: &[u8]) -> Option<(Vec<Node>, usize)> {
    let mut freq = [0u64; 256];
    for &b in data {
        freq[b as usize] += 1;
    }
    let mut nodes = Vec::new();
    // slot -> (count, node index)
    let mut tab: [Option<(u64, usize)>; 257] = [None; 257];
    for b in 0..256 {
        if freq[b] != 0 {
            tab[b] = Some((freq[b], nodes.len()));
            nodes.push(Node::Leaf(b as u8));
        }
    }
    let mut first = true;
    loop {
        let (mut a, mut b): (Option<usize>, Option<usize>) = (None, None);
        for i in 0..257 {
            let Some((f, _)) = tab[i] else { continue };
            match a {
                None => a = Some(i),
                Some(ai) if f < tab[ai].unwrap().0 => {
                    b = a;
                    a = Some(i);
                }
                Some(_) => {
                    if b.is_none_or(|bi| f < tab[bi].unwrap().0) {
                        b = Some(i);
                    }
                }
            }
        }
        let a = a?;
        let Some(b) = b else {
            return if first { None } else { Some((nodes, tab[a].unwrap().1)) };
        };
        first = false;
        let slot = tab.iter().position(Option::is_none).expect("a slot is free after the first merge");
        let (fa, na) = tab[a].unwrap();
        let (fb, nb) = tab[b].unwrap();
        tab[slot] = Some((fa + fb, nodes.len()));
        nodes.push(Node::Inner(na, nb));
        tab[a] = None;
        tab[b] = None;
    }
}

/// Writes the tree depth-first (`00 byte` leaf, `02 'L' left 'R' right 00` inner) and fills in each byte's code.
fn serialise(nodes: &[Node], root: usize, out: &mut Vec<u8>, codes: &mut [Vec<bool>]) {
    // explicit stack: (node, code so far, stage) ; stage 0 = open, 1 = after left, 2 = after right
    let mut stack: Vec<(usize, Vec<bool>, u8)> = vec![(root, Vec::new(), 0)];
    while let Some((n, code, stage)) = stack.pop() {
        match nodes[n] {
            Node::Leaf(b) => {
                out.extend_from_slice(&[0, b]);
                codes[b as usize] = code;
            }
            Node::Inner(l, r) => match stage {
                0 => {
                    out.extend_from_slice(b"\x02L");
                    let mut c = code.clone();
                    c.push(false);
                    stack.push((n, code, 1));
                    stack.push((l, c, 0));
                }
                1 => {
                    out.push(b'R');
                    let mut c = code.clone();
                    c.push(true);
                    stack.push((n, code, 2));
                    stack.push((r, c, 0));
                }
                _ => out.push(0),
            },
        }
    }
}

/// Stage 1 encoder: tree, then the codes MSB first, the last byte padded with 0 bits.
/// The original (`0x42CCD0`) refuses codes longer than 31 bits; this one does not. Not reachable with game data: a
/// Huffman code of 32 bits needs at least Fibonacci(34) = 5 702 887 input bytes (with Fibonacci-shaped symbol
/// counts), and the stage-2 data of every shipped save / scenario / tutorial is at most 2 327 976 bytes (run 47 V4).
pub fn huff(data: &[u8]) -> Result<Vec<u8>> {
    let (nodes, root) = build_tree(data).ok_or_else(|| Error::Invalid("pack: need at least two distinct bytes".into()))?;
    let mut out = Vec::with_capacity(data.len() + 1600);
    let mut codes = vec![Vec::new(); 256];
    serialise(&nodes, root, &mut out, &mut codes);
    let (mut acc, mut nbits) = (0u8, 0u8);
    for &b in data {
        for &bit in &codes[b as usize] {
            acc = acc << 1 | bit as u8;
            nbits += 1;
            if nbits == 8 {
                out.push(acc);
                (acc, nbits) = (0, 0);
            }
        }
    }
    if nbits != 0 {
        out.push(acc << (8 - nbits));
    }
    Ok(out)
}

/// Both stages: real data -> packed file bytes (inverse of `pack::unpack`).
pub fn pack(data: &[u8]) -> Result<Vec<u8>> {
    huff(&rle(data))
}

/// [`pack`] that frees the input once stage 2 (RLE) is done: the same bytes with one buffer less at the peak.
pub fn pack_owned(data: Vec<u8>) -> Result<Vec<u8>> {
    let r = rle(&data);
    drop(data);
    huff(&r)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rle_round_trip_and_limits() {
        let mut d = b"Isaac".to_vec();
        d.extend([0u8; 300]);
        d.extend((0..=255u8).cycle().take(400));
        d.push(7);
        let e = rle(&d);
        assert_eq!(&e[..7], &[0x02, b'I', b's', 0xFE, b'a', 0x01, b'c']);
        assert_eq!(crate::pack::unrle(&e), d);
    }

    #[test]
    fn pack_round_trip() {
        let d: Vec<u8> = (0..5000u32).map(|i| (i * i % 251) as u8 / 3).collect();
        assert_eq!(&crate::pack::unpack(&pack(&d).unwrap()).unwrap()[..d.len()], &d[..]);
    }
}
