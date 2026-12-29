//! Writes the icon of the `.exe` after its drawing has changed. Run: cargo run --example make_icon
use dungeon::core::picture::{Pixels, encode};
use dungeon::ui::icons::app_icon;

/// What Windows asks for: lists, the taskbar and large tiles, also on sharper screens.
const SIZES: [usize; 8] = [16, 20, 24, 32, 40, 48, 64, 256];

fn main() -> std::io::Result<()> {
    let pictures = SIZES.map(|size| {
        let rgba = app_icon(size).rgba;
        encode(&Pixels { width: size, height: size, rgba }).expect("the icon has a valid size")
    });
    // Nothing, an icon, and how many pictures.
    let mut ico: Vec<u8> =
        [0, 1, SIZES.len() as u16].iter().flat_map(|n| n.to_le_bytes()).collect();
    let mut start = 6 + 16 * SIZES.len();
    for (size, png) in SIZES.iter().zip(&pictures) {
        // A byte cannot hold 256, which is written as 0.
        ico.extend([(size % 256) as u8, (size % 256) as u8, 0, 0, 1, 0, 32, 0]);
        ico.extend((png.len() as u32).to_le_bytes());
        ico.extend((start as u32).to_le_bytes());
        start += png.len();
    }
    ico.extend(pictures.concat());
    std::fs::create_dir_all("assets")?;
    std::fs::write("assets/icon.ico", ico)
}
