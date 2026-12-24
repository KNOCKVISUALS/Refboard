//! Gives the Windows executable its icon and version info. A compiled resource (.res) is a plain
//! list of records that the MSVC linker takes as is, so this needs no resource compiler.

use std::{env, fs, path::Path};

/// Resource ids; `win32.rs` loads the icon by the first one.
const ICON_GROUP: u16 = 1;
const RT_ICON: u16 = 3;
const RT_GROUP_ICON: u16 = 14;
const RT_VERSION: u16 = 16;

fn main() {
    println!("cargo:rerun-if-changed=build.rs");
    println!("cargo:rerun-if-changed=assets/icon.ico");
    let var = |k: &str| env::var(k).unwrap_or_default();
    if var("CARGO_CFG_TARGET_OS") != "windows" || var("CARGO_CFG_TARGET_ENV") != "msvc" {
        return;
    }
    let mut res = Vec::new();
    record(&mut res, 0, 0, &[]);

    // An .ico is a directory followed by its images; a resource keeps the two apart.
    let ico = fs::read("assets/icon.ico").expect("assets/icon.ico");
    let count = u16::from_le_bytes([ico[4], ico[5]]);
    let mut dir = ico[..6].to_vec();
    for i in 0..count {
        let e = &ico[6 + i as usize * 16..][..16];
        let at = |o: usize| u32::from_le_bytes([e[o], e[o + 1], e[o + 2], e[o + 3]]) as usize;
        record(&mut res, RT_ICON, i + 1, &ico[at(12)..at(12) + at(8)]);
        dir.extend_from_slice(&e[..12]);
        dir.extend_from_slice(&(i + 1).to_le_bytes());
    }
    record(&mut res, RT_GROUP_ICON, ICON_GROUP, &dir);
    record(&mut res, RT_VERSION, 1, &version_info(&var("CARGO_PKG_VERSION")));

    let out = Path::new(&var("OUT_DIR")).join("refboard.res");
    fs::write(&out, res).expect("write resources");
    println!("cargo:rustc-link-arg-bins={}", out.display());
}

fn pad(v: &mut Vec<u8>) {
    v.resize(v.len().next_multiple_of(4), 0);
}

fn record(out: &mut Vec<u8>, kind: u16, name: u16, data: &[u8]) {
    const HEADER: u32 = 32;
    const EN_US: u16 = 0x0409;
    out.extend((data.len() as u32).to_le_bytes());
    out.extend(HEADER.to_le_bytes());
    for id in [kind, name] {
        out.extend([0xFF, 0xFF]);
        out.extend(id.to_le_bytes());
    }
    out.extend([0; 6]); // data version, memory flags
    out.extend(if kind == 0 { 0 } else { EN_US }.to_le_bytes());
    out.extend([0; 8]); // version, characteristics
    out.extend(data);
    pad(out);
}

/// One node of the version tree: header, UTF-16 key, value, children.
fn node(key: &str, value: &[u8], text: bool, children: &[Vec<u8>]) -> Vec<u8> {
    let mut v = vec![0, 0];
    let units = if text { value.len() / 2 } else { value.len() } as u16;
    v.extend(units.to_le_bytes());
    v.extend((text as u16).to_le_bytes());
    v.extend(wide(key));
    pad(&mut v);
    v.extend(value);
    for c in children {
        pad(&mut v);
        v.extend(c);
    }
    let len = v.len() as u16;
    v[..2].copy_from_slice(&len.to_le_bytes());
    v
}

fn wide(s: &str) -> Vec<u8> {
    s.encode_utf16().chain([0]).flat_map(u16::to_le_bytes).collect()
}

fn version_info(version: &str) -> Vec<u8> {
    let mut n = version.split(['.', '-']).map(|p| p.parse::<u32>().unwrap_or(0)).chain([0; 4]);
    let (major, minor, patch) = (n.next().unwrap(), n.next().unwrap(), n.next().unwrap());
    let packed = [major << 16 | minor, patch << 16];
    // VS_FIXEDFILEINFO: signature, struct version, file and product version, flags, Windows app.
    let fixed: Vec<u8> = [0xFEEF_04BD, 0x1_0000, packed[0], packed[1], packed[0], packed[1], 0x3F, 0, 0x4_0004, 1, 0, 0, 0]
        .into_iter()
        .flat_map(u32::to_le_bytes)
        .collect();
    let strings: Vec<Vec<u8>> = [
        ("CompanyName", "Refboard"),
        ("FileDescription", "Refboard"),
        ("FileVersion", version),
        ("InternalName", "refboard-native"),
        ("OriginalFilename", "refboard-native.exe"),
        ("ProductName", "Refboard"),
        ("ProductVersion", version),
    ]
    .iter()
    .map(|(k, v)| node(k, &wide(v), true, &[]))
    .collect();
    let table = node("040904B0", &[], true, &strings);
    let translation = node("Translation", &[0x09, 0x04, 0xB0, 0x04], false, &[]);
    node(
        "VS_VERSION_INFO",
        &fixed,
        false,
        &[node("StringFileInfo", &[], true, &[table]), node("VarFileInfo", &[], true, &[translation])],
    )
}
