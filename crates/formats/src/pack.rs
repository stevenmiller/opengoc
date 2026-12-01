// SPDX-License-Identifier: GPL-3.0-or-later
//! Huffman + run-length packing used by saves, scenarios, tutorials and `Names.dat` (docs/formats/pack.md).

use crate::{Error, Result};

/// Huffman code tree in a flat array: a node is either a leaf byte or the indices of its two children.
#[derive(Debug, Clone, Copy)]
enum Node {
    Leaf(u8),
    Inner(u32, u32),
}

/// Parses the depth-first tree at the start of `data`; returns the nodes (root = 0) and the tree's length in bytes.
fn read_tree(data: &[u8]) -> Result<(Vec<Node>, usize)> {
    let bad = |pos: usize, what: &str| Error::Invalid(format!("pack tree: expected {what} at {pos:#x}"));
    let mut nodes = vec![Node::Leaf(0)];
    // Explicit stack instead of recursion: (node index, state) where state 0 = left child next, 1 = right, 2 = close.
    let mut stack: Vec<(usize, u8)> = Vec::new();
    let mut pos = 0;
    // `slot` is the node index the next parsed node is written to.
    let mut slot = 0usize;
    loop {
        // parse one node header into `slot`
        match data.get(pos) {
            Some(0) => {
                let b = *data.get(pos + 1).ok_or_else(|| bad(pos + 1, "leaf byte"))?;
                nodes[slot] = Node::Leaf(b);
                pos += 2;
            }
            Some(2) if data.get(pos + 1) == Some(&b'L') => {
                pos += 2;
                let l = nodes.len();
                nodes.push(Node::Leaf(0));
                nodes.push(Node::Leaf(0));
                nodes[slot] = Node::Inner(l as u32, l as u32 + 1);
                stack.push((slot, 0));
                slot = l;
                continue;
            }
            _ => return Err(bad(pos, "node (00 or 02 'L')")),
        }
        // a subtree is complete: climb up, reading 'R' and the closing 00 as needed
        loop {
            let Some(top) = stack.last_mut() else { return Ok((nodes, pos)) };
            let Node::Inner(_, right) = nodes[top.0] else { unreachable!() };
            if top.1 == 0 {
                if data.get(pos) != Some(&b'R') {
                    return Err(bad(pos, "'R'"));
                }
                pos += 1;
                top.1 = 1;
                slot = right as usize;
                break;
            }
            if data.get(pos) != Some(&0) {
                return Err(bad(pos, "00 closing a node"));
            }
            pos += 1;
            stack.pop();
        }
    }
}

/// Stage 1: Huffman-decode the whole file (bits MSB first, 0 = left).
pub fn unhuff(data: &[u8]) -> Result<Vec<u8>> {
    let (nodes, start) = read_tree(data)?;
    if let Node::Leaf(_) = nodes[0] {
        return Err(Error::Invalid("pack tree: root is a leaf".into()));
    }
    let mut out = Vec::with_capacity(data.len() * 3 / 2);
    let mut n = 0usize;
    for &byte in &data[start..] {
        for k in (0..8).rev() {
            let Node::Inner(l, r) = nodes[n] else { unreachable!() };
            n = if byte >> k & 1 == 0 { l } else { r } as usize;
            if let Node::Leaf(b) = nodes[n] {
                out.push(b);
                n = 0;
            }
        }
    }
    Ok(out)
}

/// Stage 2: signed run-length decode (0x42D2C0). Like the original, a code whose bytes run past the end of the
/// input still writes its full length, repeating the last byte value read (the game ignores the read failure and
/// reuses its byte variable). This only happens in the junk produced by the Huffman padding bits.
pub fn unrle(data: &[u8]) -> Vec<u8> {
    let mut out = Vec::with_capacity(data.len() * 2);
    let mut i = 0;
    let mut last = 0u8;
    let next = |i: &mut usize, last: &mut u8| {
        if let Some(&b) = data.get(*i) {
            *last = b;
        }
        *i += 1;
        *last
    };
    while i < data.len() {
        let n = data[i] as i8;
        i += 1;
        if n > 0 {
            for _ in 0..n {
                let b = next(&mut i, &mut last);
                out.push(b);
            }
        } else if n < 0 {
            let b = next(&mut i, &mut last);
            out.resize(out.len() + n.unsigned_abs() as usize, b);
        }
    }
    out
}

/// Both stages: packed file bytes -> real data.
pub fn unpack(data: &[u8]) -> Result<Vec<u8>> {
    Ok(unrle(&unhuff(data)?))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rle_literal_and_run() {
        assert_eq!(unrle(&[0x02, b'I', b's', 0xFE, b'a', 0x01, b'c', 0xFD, 0]), b"Isaac\0\0\0");
        // a literal running past the end repeats the last byte read
        assert_eq!(unrle(&[0x03, b'x']), b"xxx");
    }

    #[test]
    fn tiny_tree() {
        // tree: root(L: 'a', R: root2(L: 'b', R: 'c'))  -> codes a=0, b=10, c=11
        let mut d = vec![2, b'L', 0, b'a', b'R', 2, b'L', 0, b'b', b'R', 0, b'c', 0, 0];
        d.push(0b0101_1000); // a, b, c, then padding bits decode to a, a, a
        assert_eq!(unhuff(&d).unwrap(), b"abcaaa");
    }

    #[test]
    fn names_dat_has_names() {
        let Some(g) = crate::test_game_dir() else { return };
        let d = unpack(&g.read("Data/Names/Names.dat").unwrap()).unwrap();
        assert_eq!(d.len(), 163_196);
        assert!(d.windows(7).any(|w| w == b"Abraham"));
    }

    #[test]
    fn scenarios_unpack() {
        let Some(g) = crate::test_game_dir() else { return };
        let d = unpack(&g.read("Scenarios/Scene1.dat").unwrap()).unwrap();
        assert_eq!(d.len(), 3_054_521);
    }
}
