//! Puts the icon, the name and the version into the `.exe`, where Explorer and the Task Manager look
//! for them. The linker of Visual Studio takes a finished resource file, so this writes one itself
//! instead of needing a resource compiler.
use std::error::Error;
use std::path::Path;
use std::{env, fs};

const ICON: u16 = 3;
const ICON_GROUP: u16 = 14;
const VERSION: u16 = 16;
/// American English, as the texts below.
const LANGUAGE: u16 = 0x409;
const UNICODE: u16 = 1200;

fn main() -> Result<(), Box<dyn Error>> {
    println!("cargo:rerun-if-changed=build.rs");
    println!("cargo:rerun-if-changed=assets/icon.ico");
    if env::var("CARGO_CFG_TARGET_ENV")? != "msvc" {
        return Ok(());
    }
    // A resource file begins with an empty resource.
    let mut res = Vec::new();
    add(&mut res, 0, 0, &[]);
    add_icon(&mut res, &fs::read("assets/icon.ico")?)?;
    add(&mut res, VERSION, 1, &version_info(&env::var("CARGO_PKG_VERSION")?)?);
    let path = Path::new(&env::var("OUT_DIR")?).join("program.res");
    fs::write(&path, res)?;
    println!("cargo:rustc-link-arg-bins={}", path.display());
    Ok(())
}

fn add(res: &mut Vec<u8>, kind: u16, id: u16, data: &[u8]) {
    const HEADER: u32 = 32;
    res.extend((data.len() as u32).to_le_bytes());
    res.extend(HEADER.to_le_bytes());
    // The mark says that a number follows instead of a name.
    for part in [0xFFFF, kind, 0xFFFF, id] {
        res.extend(part.to_le_bytes());
    }
    let language = if kind == 0 { 0 } else { LANGUAGE };
    res.extend(0u32.to_le_bytes());
    res.extend(0u16.to_le_bytes());
    res.extend(language.to_le_bytes());
    res.extend([0; 8]);
    res.extend(data);
    align(res);
}

/// An `.ico` file says where each picture is. In a program each is a resource with a number.
fn add_icon(res: &mut Vec<u8>, ico: &[u8]) -> Result<(), Box<dyn Error>> {
    let count = ico.get(4).copied().ok_or("the icon is empty")?;
    let mut group = ico[..6].to_vec();
    for i in 0..usize::from(count) {
        let entry = &ico[6 + i * 16..22 + i * 16];
        let number = |at: usize| u32::from_le_bytes([0, 1, 2, 3].map(|k| entry[at + k])) as usize;
        let id = i as u16 + 1;
        add(res, ICON, id, &ico[number(12)..number(12) + number(8)]);
        group.extend(&entry[..12]);
        group.extend(id.to_le_bytes());
    }
    add(res, ICON_GROUP, 1, &group);
    Ok(())
}

fn version_info(version: &str) -> Result<Vec<u8>, Box<dyn Error>> {
    let numbers: Vec<u32> = version.split('.').map(str::parse).collect::<Result<_, _>>()?;
    let [major, minor, patch] = numbers[..] else {
        return Err("the version needs three numbers".into());
    };
    let (high, low) = (major << 16 | minor, patch << 16);
    // Signature, layout, file and product version, no flags, for Windows, a program.
    let fixed = [0xFEEF_04BD, 0x1_0000, high, low, high, low, 0x3F, 0, 0x4_0004, 1, 0, 0, 0];
    let fixed: Vec<u8> = fixed.iter().flat_map(|n: &u32| n.to_le_bytes()).collect();

    let texts = [
        ("FileDescription", "Mind Dungeon"),
        ("FileVersion", version),
        ("LegalCopyright", "Copyright (c) 2026 Seyit Bulat, MIT License"),
        ("OriginalFilename", "minddungeon.exe"),
        ("ProductName", "Mind Dungeon"),
        ("ProductVersion", version),
    ];
    let texts: Vec<Vec<u8>> = texts
        .iter()
        .map(|(key, text)| node(key, true, text.encode_utf16().count() + 1, &wide(text), &[]))
        .collect();
    let table = node(&format!("{LANGUAGE:04x}{UNICODE:04x}"), true, 0, &[], &texts);
    let known: Vec<u8> = [LANGUAGE, UNICODE].iter().flat_map(|n| n.to_le_bytes()).collect();
    let known = node("Translation", false, known.len(), &known, &[]);
    let children = [
        node("StringFileInfo", true, 0, &[], &[table]),
        node("VarFileInfo", true, 0, &[], &[known]),
    ];
    Ok(node("VS_VERSION_INFO", false, fixed.len(), &fixed, &children))
}

/// One part of the version resource. `length` counts letters for a text and bytes otherwise.
fn node(key: &str, text: bool, length: usize, value: &[u8], children: &[Vec<u8>]) -> Vec<u8> {
    let mut out = vec![0, 0];
    out.extend((length as u16).to_le_bytes());
    out.extend(u16::from(text).to_le_bytes());
    out.extend(wide(key));
    align(&mut out);
    out.extend(value);
    for child in children {
        align(&mut out);
        out.extend(child);
    }
    let size = (out.len() as u16).to_le_bytes();
    out[..2].copy_from_slice(&size);
    out
}

/// Windows text with its closing zero.
fn wide(text: &str) -> Vec<u8> {
    text.encode_utf16().chain([0]).flat_map(u16::to_le_bytes).collect()
}

fn align(out: &mut Vec<u8>) {
    out.resize(out.len().next_multiple_of(4), 0);
}
