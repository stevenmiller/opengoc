// SPDX-License-Identifier: GPL-3.0-or-later
// Shared build-script helper: writes an AMD64 COFF resource object without windres.
use std::{env, fs, path::PathBuf};

fn u16le(b: &mut Vec<u8>, n: u16) {
    b.extend(n.to_le_bytes());
}
fn u32le(b: &mut Vec<u8>, n: u32) {
    b.extend(n.to_le_bytes());
}
fn set32(b: &mut [u8], p: usize, n: u32) {
    b[p..p + 4].copy_from_slice(&n.to_le_bytes());
}
fn align(b: &mut Vec<u8>) {
    while b.len() % 4 != 0 {
        b.push(0);
    }
}
fn utf16(b: &mut Vec<u8>, s: &str) {
    for c in s.encode_utf16().chain(Some(0)) {
        u16le(b, c);
    }
}
fn block(key: &str, value: &[u8], text: bool, children: &[Vec<u8>]) -> Vec<u8> {
    let mut b = vec![0; 6];
    utf16(&mut b, key);
    align(&mut b);
    b.extend(value);
    align(&mut b);
    for c in children {
        b.extend(c);
        align(&mut b);
    }
    let len = b.len() as u16;
    b[..2].copy_from_slice(&len.to_le_bytes());
    b[2..4]
        .copy_from_slice(&(if text { value.len() / 2 } else { value.len() } as u16).to_le_bytes());
    b[4..6].copy_from_slice(&(text as u16).to_le_bytes());
    b
}
fn string(k: &str, v: &str) -> Vec<u8> {
    let mut b = Vec::new();
    utf16(&mut b, v);
    block(k, &b, true, &[])
}
fn version() -> Vec<u8> {
    let v = env::var("CARGO_PKG_VERSION").unwrap();
    let mut n = [0u32; 4];
    for (i, x) in v.split('.').take(4).enumerate() {
        n[i] = x.parse().unwrap_or(0).min(65535);
    }
    let mut fixed = Vec::new();
    for x in [
        0xfeef04bd,
        0x10000,
        n[0] << 16 | n[1],
        n[2] << 16 | n[3],
        n[0] << 16 | n[1],
        n[2] << 16 | n[3],
        0x3f,
        0,
        0x40004,
        1,
        0,
        0,
        0,
    ] {
        u32le(&mut fixed, x);
    }
    let strings = block(
        "040904b0",
        &[],
        true,
        &[
            string(concat!("File", "Description"), "OpenGOC application"),
            string(concat!("Company", "Name"), "OpenGOC contributors"),
            string(concat!("File", "Version"), &v),
            string(concat!("Product", "Version"), &v),
        ],
    );
    let info = block(concat!("String", "File", "Info"), &[], true, &[strings]);
    let mut trans = Vec::new();
    u16le(&mut trans, 0x409);
    u16le(&mut trans, 1200);
    let var = block(
        concat!("Var", "File", "Info"),
        &[],
        true,
        &[block(concat!("Trans", "lation"), &trans, false, &[])],
    );
    block(
        concat!("VS_", "VERSION_", "INFO"),
        &fixed,
        false,
        &[info, var],
    )
}
fn r16(b: &[u8], p: usize) -> usize {
    u16::from_le_bytes(b[p..p + 2].try_into().unwrap()) as usize
}
fn r32(b: &[u8], p: usize) -> usize {
    u32::from_le_bytes(b[p..p + 4].try_into().unwrap()) as usize
}
// Resource tree has numeric type/name/language directories and IMAGE_RESOURCE_DATA_ENTRY leaves.
#[allow(dead_code)]
pub fn embed(icon: &str) {
    embed_with_manifest(icon, None);
}
/// The icon and version, with an application manifest as resource 1 when one is given.
pub fn embed_with_manifest(icon: &str, manifest: Option<&str>) {
    if env::var("CARGO_CFG_TARGET_OS").unwrap() != "windows" {
        return;
    }
    assert_eq!(
        env::var("CARGO_CFG_TARGET_ARCH").unwrap(),
        "x86_64",
        "resource writer supports x86_64"
    );
    let path = PathBuf::from(env::var("CARGO_MANIFEST_DIR").unwrap())
        .join("../../assets")
        .join(icon);
    println!("cargo:rerun-if-changed={}", path.display());
    let ico = fs::read(path).unwrap();
    let count = r16(&ico, 4);
    let mut group = Vec::new();
    u16le(&mut group, 0);
    u16le(&mut group, 1);
    u16le(&mut group, count as u16);
    let mut icons = Vec::new();
    for i in 0..count {
        let p = 6 + i * 16;
        let size = r32(&ico, p + 8);
        let off = r32(&ico, p + 12);
        group.extend(&ico[p..p + 12]);
        u16le(&mut group, (i + 1) as u16);
        icons.push(ico[off..off + size].to_vec());
    }
    let mut types = vec![(3u32, icons), (14, vec![group]), (16, vec![version()])];
    if let Some(text) = manifest {
        types.push((24, vec![text.as_bytes().to_vec()]));
    }
    let mut res = vec![0u8; 16 + 8 * types.len()];
    res[14..16].copy_from_slice(&(types.len() as u16).to_le_bytes());
    let mut leaves = Vec::new();
    for (ti, (ty, items)) in types.iter().enumerate() {
        let dir = res.len();
        res.resize(dir + 16 + 8 * items.len(), 0);
        res[dir + 14..dir + 16].copy_from_slice(&(items.len() as u16).to_le_bytes());
        set32(&mut res, 16 + ti * 8, *ty);
        set32(&mut res, 20 + ti * 8, 0x80000000 | dir as u32);
        for (i, item) in items.iter().enumerate() {
            let lang = res.len();
            res.resize(lang + 24, 0);
            res[lang + 14..lang + 16].copy_from_slice(&1u16.to_le_bytes());
            set32(&mut res, dir + 16 + i * 8, (i + 1) as u32);
            set32(&mut res, dir + 20 + i * 8, 0x80000000 | lang as u32);
            let entry = res.len();
            res.resize(entry + 16, 0);
            set32(&mut res, lang + 16, 0x409);
            set32(&mut res, lang + 20, entry as u32);
            leaves.push((entry, item));
        }
    }
    let mut reloc = Vec::new();
    for (entry, data) in leaves {
        align(&mut res);
        let off = res.len();
        res.extend(data);
        set32(&mut res, entry, off as u32);
        set32(&mut res, entry + 4, data.len() as u32);
        u32le(&mut reloc, entry as u32);
        u32le(&mut reloc, 0);
        u16le(&mut reloc, 3); // AMD64_ADDR32NB
    }
    let nreloc = reloc.len() / 10;
    let mut obj = Vec::new();
    u16le(&mut obj, 0x8664);
    u16le(&mut obj, 1);
    u32le(&mut obj, 0);
    u32le(&mut obj, (60 + res.len() + reloc.len()) as u32);
    u32le(&mut obj, 1);
    u16le(&mut obj, 0);
    u16le(&mut obj, 0);
    obj.extend(b".rsrc\0\0\0");
    u32le(&mut obj, 0);
    u32le(&mut obj, 0);
    u32le(&mut obj, res.len() as u32);
    u32le(&mut obj, 60);
    u32le(&mut obj, (60 + res.len()) as u32);
    u32le(&mut obj, 0);
    u16le(&mut obj, nreloc as u16);
    u16le(&mut obj, 0);
    u32le(&mut obj, 0x40000040);
    obj.extend(res);
    obj.extend(reloc);
    obj.extend(b".rsrc\0\0\0");
    u32le(&mut obj, 0);
    u16le(&mut obj, 1);
    u16le(&mut obj, 0);
    obj.push(3);
    obj.push(0);
    u32le(&mut obj, 4);
    let out = PathBuf::from(env::var("OUT_DIR").unwrap()).join("icon-resource.o");
    fs::write(&out, obj).unwrap();
    println!("cargo:rustc-link-arg={}", out.display());
}
