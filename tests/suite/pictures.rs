use crate::common::{CTRL, CTRL_SHIFT, TestApp};
use dungeon::core::canvas::{Canvas, NodeContent};
use dungeon::core::lang::Lang;
use dungeon::core::picture::{Pixels, decode, encode, is_picture, size};
use dungeon::core::vault::Vault;
use dungeon::ui::app::{Action, OpenDoc};
use dungeon::ui::canvas_view::Tool;
use dungeon::ui::insert::Clip;
use dungeon::ui::pictures::{Picture, Pictures};
use eframe::egui::{DroppedFile, Event, Key, Modifiers, Pos2, Rect, Shape, TextureId, pos2, vec2};
use egui_kittest::kittest::Queryable as _;
use std::cell::RefCell;
use std::path::{Path, PathBuf};
use std::time::Duration;

const NONE: Modifiers = Modifiers::NONE;
const MAP: Rect = Rect::from_min_max(pos2(260.0, 56.0), pos2(1200.0, 800.0));

/// Left half red, right half blue, so that turning and cutting can be seen.
fn picture(width: usize, height: usize) -> Pixels {
    let point = |i: usize| if i % width < width / 2 { [255, 0, 0, 255] } else { [0, 0, 255, 255] };
    Pixels { width, height, rgba: (0..width * height).flat_map(point).collect() }
}

fn png(width: usize, height: usize) -> Vec<u8> {
    encode(&picture(width, height)).unwrap()
}

mod core {
    use super::*;
    use image::codecs::jpeg::JpegEncoder;
    use image::{ExtendedColorType, ImageEncoder as _};
    use std::time::Instant;

    /// A photo as a phone saves it: lying on its side, with a note on how it was held.
    fn turned_jpeg(width: usize, height: usize, orientation: u8) -> Vec<u8> {
        let rgb: Vec<u8> =
            picture(width, height).rgba.chunks(4).flat_map(|p| [p[0], p[1], p[2]]).collect();
        let mut jpeg = Vec::new();
        let encoder = JpegEncoder::new_with_quality(&mut jpeg, 95);
        encoder.write_image(&rgb, width as u32, height as u32, ExtendedColorType::Rgb8).unwrap();
        let mut exif = b"Exif\0\0II*\0\x08\0\0\0\x01\0\x12\x01\x03\0\x01\0\0\0".to_vec();
        exif.extend([orientation, 0, 0, 0, 0, 0, 0, 0]);
        let len = (exif.len() + 2) as u16;
        let mut out = jpeg[..2].to_vec();
        out.extend([0xFF, 0xE1]);
        out.extend(len.to_be_bytes());
        out.extend(exif);
        out.extend(&jpeg[2..]);
        out
    }

    #[test]
    fn names_of_pictures() {
        for name in ["a.png", "Pictures/a b.JPG", "a.jpeg", "x.y.Bmp"] {
            assert!(is_picture(name), "{name}");
        }
        for name in ["a.md", "a.board", "png", "a.png.md", "", "a.webp", "a.pn"] {
            assert!(!is_picture(name), "{name}");
        }
    }

    #[test]
    fn written_pictures_are_read_back() {
        let p = picture(40, 30);
        let bytes = encode(&p).unwrap();
        assert_eq!(size(&bytes), Some((40, 30)));
        assert_eq!(decode(&bytes, 2048), Some(p));
        let broken = Pixels { width: 5, height: 5, rgba: vec![0; 7] };
        assert_eq!(encode(&broken), None);
        assert_eq!(encode(&Pixels { width: 0, height: 0, rgba: vec![] }), None);
    }

    #[test]
    fn large_pictures_are_made_smaller() {
        let p = decode(&png(3000, 1000), 600).unwrap();
        assert_eq!((p.width, p.height, p.rgba.len()), (600, 200, 600 * 200 * 4));
        assert_eq!(
            (&p.rgba[..4], &p.rgba[p.rgba.len() - 4..]),
            (&[255, 0, 0, 255][..], &[0, 0, 255, 255][..])
        );
    }

    #[test]
    fn photos_stand_upright() {
        // 6: held upright, the camera turned a quarter to the left.
        let bytes = turned_jpeg(64, 32, 6);
        assert_eq!(size(&bytes), Some((32, 64)));
        let p = decode(&bytes, 2048).unwrap();
        assert_eq!((p.width, p.height), (32, 64));
        // What was left is now on top.
        let red = |i: usize| p.rgba[i * 4] > 200 && p.rgba[i * 4 + 2] < 60;
        assert!(red(5 * 32 + 16) && !red(58 * 32 + 16));
        assert_eq!(size(&turned_jpeg(64, 32, 1)), Some((64, 32)));
        // Made smaller first, it still turns.
        let p = decode(&bytes, 16).unwrap();
        assert_eq!((p.width, p.height), (8, 16));
    }

    #[test]
    fn what_is_no_picture_is_refused_quickly() {
        let start = Instant::now();
        let whole = png(200, 200);
        // A header that promises more points than any memory holds.
        let mut giant = whole.clone();
        giant[16..24].copy_from_slice(&[0, 0, 0xEA, 0x60, 0, 0, 0xEA, 0x60]);
        for bytes in
            [&b""[..], b"text", b"\x89PNG", b"\xFF\xD8\xFF", &whole[..whole.len() / 2], &giant]
        {
            assert_eq!(decode(bytes, 2048), None);
        }
        assert_eq!(size(b"BM"), None);
        assert!(start.elapsed() < Duration::from_secs(2), "{:?}", start.elapsed());
    }

    fn crc(bytes: &[u8]) -> u32 {
        !bytes.iter().fold(!0u32, |crc, b| {
            (0..8).fold(crc ^ u32::from(*b), |c, _| {
                if c & 1 == 1 { (c >> 1) ^ 0xEDB8_8320 } else { c >> 1 }
            })
        })
    }

    /// A small file can claim any size. Making room for it would end the program, and end it again
    /// at every start, because the map opens by itself.
    #[test]
    fn false_sizes_are_refused() {
        for side in [200_000u32, 60_000, 11_000] {
            let mut bytes = png(20, 20);
            bytes[16..20].copy_from_slice(&side.to_be_bytes());
            bytes[20..24].copy_from_slice(&side.to_be_bytes());
            let sum = crc(&bytes[12..29]);
            bytes[29..33].copy_from_slice(&sum.to_be_bytes());
            assert_eq!((size(&bytes), decode(&bytes, 2048)), (None, None), "{side}");
        }
        let mut bytes = png(20, 20);
        let sum = crc(&bytes[12..29]);
        bytes[29..33].copy_from_slice(&sum.to_be_bytes());
        assert_eq!(size(&bytes), Some((20, 20)), "the sum of this test is wrong");
    }

    #[test]
    fn cards_of_thin_pictures_can_be_held() {
        use dungeon::ui::cards::picture_size;
        for (points, want) in [
            ((4000, 2000), vec2(360.0, 180.0)),
            ((200, 100), vec2(200.0, 100.0)),
            ((1, 10_000), vec2(24.0, 360.0)),
            ((10_000, 1), vec2(360.0, 24.0)),
        ] {
            let size = picture_size(points);
            assert!((size - want).abs().max_elem() < 0.01, "{points:?} {size:?}");
        }
    }

    #[test]
    fn files_get_a_folder_and_a_free_name() {
        let dir = tempfile::tempdir().unwrap();
        let vault = Vault::open(dir.path()).unwrap();
        for want in ["Pictures/a.png", "Pictures/a 2.png", "Pictures/a 3.png"] {
            assert_eq!(
                vault.create_picture("Pictures", "a", "png", want.as_bytes()).unwrap(),
                want
            );
        }
        for name in ["Pictures/a.png", "Pictures/a 2.png"] {
            assert_eq!(std::fs::read(vault.abs(name)).unwrap(), name.as_bytes());
        }
        // The folder of the notes was taken away: it must not come back with one picture in it.
        let gone = dir.path().join("x");
        std::fs::create_dir(&gone).unwrap();
        let vault = Vault::open(&gone).unwrap();
        std::fs::remove_dir(&gone).unwrap();
        assert!(vault.create_picture("Pictures", "a", "png", b"x").is_err());
        assert!(!gone.exists());
    }

    #[test]
    fn a_picture_keeps_its_shape() {
        let mut c = Canvas::default();
        let file = NodeContent::File { file: "a.png".into() };
        let id = c.add_node(pos2(0.0, 0.0), vec2(300.0, 100.0), file);
        c.scale(id, 600.0);
        assert_eq!(c.nodes[0].rect().size(), vec2(600.0, 200.0));
        for width in [10.0, 0.0, -100.0] {
            c.scale(id, width);
            let size = c.nodes[0].rect().size();
            assert!(
                (size.x - 64.0).abs() < 0.01 && (size.x / size.y - 3.0).abs() < 0.01,
                "{size:?}"
            );
        }
        c.scale(id, f32::NAN);
        assert!(c.nodes[0].width.is_finite());
    }
}

mod ui {
    use super::*;

    thread_local! {
        static PICKED: RefCell<Vec<PathBuf>> = const { RefCell::new(Vec::new()) };
    }

    fn new_map(files: &[(&str, &str)]) -> TestApp {
        let mut d = TestApp::with_files(files);
        d.h.state_mut().clipboard = || Some(Clip::Picture(picture(400, 200)));
        d.h.state_mut().pick = || PICKED.with_borrow(Clone::clone);
        d.press(CTRL_SHIFT, Key::N);
        d.h.run_steps(3);
        d
    }

    fn raw_key(d: &mut TestApp, key: Key, pressed: bool, modifiers: Modifiers) {
        d.h.input_mut().modifiers = modifiers;
        let physical_key = None;
        d.h.input_mut().events.push(Event::Key {
            key,
            physical_key,
            pressed,
            repeat: false,
            modifiers,
        });
        d.h.run_steps(1);
    }

    /// What egui hears of Ctrl+V when a picture is in the clipboard: only that `V` comes up.
    fn paste(d: &mut TestApp) {
        d.h.input_mut().modifiers = CTRL;
        d.h.run_steps(1);
        raw_key(d, Key::V, false, CTRL);
        d.h.input_mut().modifiers = NONE;
        d.h.run_steps(3);
    }

    fn drop_files(d: &mut TestApp, files: &[PathBuf]) {
        let file = |p: &PathBuf| DroppedFile { path: Some(p.clone()), ..Default::default() };
        d.h.input_mut().dropped_files = files.iter().map(file).collect();
        d.h.run_steps(1);
        d.h.input_mut().dropped_files.clear();
    }

    fn cards(d: &TestApp) -> Vec<String> {
        let nodes = d.canvas_view().canvas.nodes.iter();
        let files = nodes.map(|n| match &n.content {
            NodeContent::File { file } => file.clone(),
            NodeContent::Text { text } => format!("text {text}"),
        });
        files.collect()
    }

    fn pictures(d: &TestApp) -> Vec<String> {
        let all = std::fs::read_dir(d.dir.path().join("Pictures"));
        let mut all: Vec<String> = all
            .map(|all| all.map(|e| e.unwrap().file_name().into_string().unwrap()).collect())
            .unwrap_or_default();
        all.sort();
        all
    }

    /// Reading happens in the background, so this waits for real time to pass.
    fn wait_for(d: &mut TestApp, what: &str, ready: impl Fn(&TestApp) -> bool) {
        for _ in 0..500 {
            d.h.run_steps(1);
            if ready(d) {
                return;
            }
            std::thread::sleep(Duration::from_millis(10));
        }
        panic!("{what} did not come");
    }

    /// Where pictures were painted.
    fn painted(d: &TestApp) -> Vec<Rect> {
        let shapes = d.h.output().shapes.iter();
        let rects = shapes.filter_map(|s| match &s.shape {
            Shape::Rect(r) if r.fill_texture_id() != TextureId::default() => Some(r.rect),
            _ => None,
        });
        rects.collect()
    }

    fn says(d: &TestApp, part: &str) -> bool {
        fn any(shape: &Shape, part: &str) -> bool {
            match shape {
                Shape::Vec(all) => all.iter().any(|s| any(s, part)),
                Shape::Text(t) => t.galley.job.text.contains(part),
                _ => false,
            }
        }
        d.h.output().shapes.iter().any(|s| any(&s.shape, part))
    }

    fn screen(d: &TestApp, card: usize) -> Rect {
        let v = d.canvas_view();
        v.camera.rect_to_screen(v.canvas.nodes[card].rect(), MAP)
    }

    #[test]
    fn pasted_pictures_land_on_the_map_and_in_the_folder() {
        let mut d = new_map(&[]);
        paste(&mut d);
        assert_eq!(cards(&d), ["Pictures/Picture.png"]);
        let bytes = std::fs::read(d.dir.path().join("Pictures/Picture.png")).unwrap();
        assert_eq!(decode(&bytes, 2048), Some(picture(400, 200)));
        // In sight, in its own shape, and in hand.
        let card = d.canvas_view().canvas.nodes[0].rect();
        assert_eq!(card.size(), vec2(360.0, 180.0));
        assert!(MAP.contains_rect(screen(&d, 0)));
        assert_eq!((d.canvas_view().tool, d.canvas_view().selection.len()), (Tool::Select, 1));
        // The map is saved already.
        let saved = Canvas::parse(&d.read_file("Untitled map.board")).unwrap();
        assert_eq!(saved, d.canvas_view().canvas);
        paste(&mut d);
        assert_eq!(cards(&d), ["Pictures/Picture.png", "Pictures/Picture 2.png"]);
        let nodes = &d.canvas_view().canvas.nodes;
        assert!(!nodes[0].rect().intersects(nodes[1].rect()));
        // One step back takes the card. The file stays: nothing is ever deleted by itself.
        d.press(CTRL, Key::Z);
        assert_eq!((cards(&d).len(), pictures(&d).len()), (1, 2));
        assert_eq!(d.app().status, None);
    }

    #[test]
    fn picture_is_painted_in_its_card() {
        let mut d = new_map(&[]);
        paste(&mut d);
        wait_for(&mut d, "the picture", |d| !painted(d).is_empty());
        let (place, card) = (painted(&d)[0], screen(&d, 0));
        assert!(
            (place.min - card.min).abs().max_elem() < 1.0
                && (place.max - card.max).abs().max_elem() < 1.0
        );
    }

    #[test]
    fn only_a_picture_on_a_map_is_pasted() {
        let mut d = new_map(&[("a.md", "")]);
        // The letter, which chooses a tool.
        d.press(NONE, Key::V);
        // A text: egui reports it when the key goes down.
        d.h.input_mut().modifiers = CTRL;
        d.h.event(Event::Paste("text".into()));
        d.h.run_steps(1);
        raw_key(&mut d, Key::V, false, CTRL);
        // Letting go of `V` long after some other shortcut.
        d.h.input_mut().modifiers = NONE;
        d.h.run_steps(90);
        raw_key(&mut d, Key::V, false, NONE);
        assert!(cards(&d).is_empty());
        // While a card is written, and behind a dialog.
        d.press(NONE, Key::T);
        d.click_at((600.0, 300.0));
        d.h.run_steps(2);
        d.type_text("one");
        paste(&mut d);
        d.press(NONE, Key::Escape);
        d.press(NONE, Key::F1);
        paste(&mut d);
        d.press(NONE, Key::Escape);
        assert_eq!(cards(&d), ["text one"]);
        d.h.state_mut().apply(Action::Open("a.md".into()));
        d.h.run_steps(3);
        paste(&mut d);
        assert!(pictures(&d).is_empty());
        // Nothing in the clipboard.
        d.press(CTRL_SHIFT, Key::N);
        d.h.state_mut().clipboard = || None;
        paste(&mut d);
        assert_eq!((cards(&d).len(), d.app().status.as_ref()), (0, None));
    }

    #[test]
    fn ctrl_may_come_up_before_the_letter() {
        let mut d = new_map(&[]);
        d.h.input_mut().modifiers = CTRL;
        d.h.run_steps(1);
        d.h.input_mut().modifiers = NONE;
        d.h.run_steps(2);
        raw_key(&mut d, Key::V, false, NONE);
        d.h.run_steps(2);
        assert_eq!(cards(&d).len(), 1);
    }

    #[test]
    fn dropped_files_lie_where_they_were_let_go() {
        let outside = tempfile::tempdir().unwrap();
        let photo = outside.path().join("Café photo.PNG");
        std::fs::write(&photo, png(300, 600)).unwrap();
        let mut d = new_map(&[]);
        drop_files(&mut d, std::slice::from_ref(&photo));
        assert!(cards(&d).is_empty(), "the place is not known yet");
        d.h.event(Event::PointerMoved(pos2(900.0, 300.0)));
        d.h.run_steps(3);
        assert_eq!(cards(&d), ["Pictures/Café photo.png"]);
        assert_eq!(d.canvas_view().canvas.nodes[0].rect().size(), vec2(180.0, 360.0));
        assert!(screen(&d, 0).center().distance(pos2(900.0, 300.0)) < 1.0);
        assert!(photo.exists());
        // Without a word about the place it goes to the middle.
        let two = [photo.clone(), photo.clone()];
        drop_files(&mut d, &two);
        d.h.run_steps(40);
        assert_eq!(cards(&d).len(), 3);
        assert!(d.canvas_view().canvas.nodes[1..].iter().all(|n| n.rect().center().x.abs() < 1.0));
    }

    #[test]
    fn picture_that_is_in_the_folder_is_not_copied() {
        let mut d = new_map(&[]);
        let here = d.dir.path().join("Trip");
        std::fs::create_dir(&here).unwrap();
        std::fs::write(here.join("home.png"), png(50, 50)).unwrap();
        drop_files(&mut d, &[here.join("home.png")]);
        d.h.run_steps(40);
        assert_eq!((cards(&d), pictures(&d).len()), (vec!["Trip/home.png".to_owned()], 0));
        // A small one is not blown up to the size of a photo.
        assert_eq!(d.canvas_view().canvas.nodes[0].rect().size(), vec2(96.0, 96.0));
    }

    #[test]
    fn what_cannot_be_shown_is_not_taken() {
        let outside = tempfile::tempdir().unwrap();
        let path = |name: &str| outside.path().join(name);
        std::fs::write(path("note.txt"), "text").unwrap();
        std::fs::write(path("fake.png"), "no picture").unwrap();
        std::fs::write(path("real.png"), png(20, 10)).unwrap();
        let mut d = new_map(&[("a.md", "")]);
        for name in ["note.txt", "fake.png", "gone.png"] {
            d.h.state_mut().status = None;
            drop_files(&mut d, &[path(name)]);
            d.h.run_steps(40);
            assert!(d.app().status.is_some(), "{name}");
        }
        assert!(cards(&d).is_empty() && pictures(&d).is_empty());
        // Far too large to be a picture: it is not even read.
        let film = path("film.png");
        std::fs::File::create(&film).unwrap().set_len(3 << 30).unwrap();
        d.h.state_mut().status = None;
        let start = std::time::Instant::now();
        drop_files(&mut d, &[film]);
        d.h.run_steps(40);
        assert!(d.app().status.is_some() && start.elapsed() < Duration::from_secs(1));
        // One bad file does not keep the good one away.
        drop_files(&mut d, &[path("note.txt"), path("real.png")]);
        d.h.run_steps(40);
        assert_eq!(cards(&d), ["Pictures/real.png"]);
        // A note has no place for it.
        d.h.state_mut().apply(Action::Open("a.md".into()));
        d.h.state_mut().status = None;
        drop_files(&mut d, &[path("real.png")]);
        d.h.run_steps(40);
        assert!(d.app().status.as_ref().unwrap().contains("maps"));
        assert_eq!((pictures(&d).len(), d.read_file("a.md").len()), (1, 0));
    }

    #[test]
    fn button_asks_for_files() {
        let outside = tempfile::tempdir().unwrap();
        let file = outside.path().join("con.png");
        let _ = std::fs::write(outside.path().join("plan.jpg"), png(100, 100));
        PICKED.set(vec![outside.path().join("plan.jpg")]);
        let mut d = new_map(&[]);
        let at = d.h.get_by_label("Picture").rect().center();
        d.click_at((at.x, at.y));
        d.h.run_steps(3);
        assert_eq!(cards(&d), ["Pictures/plan.jpg"], "{file:?}");
        PICKED.set(vec![]);
        let at = d.h.get_by_label("Picture").rect().center();
        d.click_at((at.x, at.y));
        d.h.run_steps(3);
        assert_eq!((cards(&d).len(), d.app().status.as_ref()), (1, None));
    }

    #[test]
    fn copied_files_are_pasted_too() {
        let outside = tempfile::tempdir().unwrap();
        let files: Vec<PathBuf> = ["a.png", "b.png"].map(|n| outside.path().join(n)).to_vec();
        for file in &files {
            std::fs::write(file, png(100, 100)).unwrap();
        }
        PICKED.set(files);
        let mut d = new_map(&[]);
        d.h.state_mut().clipboard = || Some(Clip::Files(PICKED.with_borrow(Clone::clone)));
        paste(&mut d);
        assert_eq!(cards(&d), ["Pictures/a.png", "Pictures/b.png"]);
    }

    /// A map can hold more photos than fit into memory.
    #[test]
    fn pictures_out_of_sight_leave_the_memory() {
        let dir = tempfile::tempdir().unwrap();
        for i in 0..6 {
            std::fs::write(dir.path().join(format!("{i}.png")), png(100, 100)).unwrap();
        }
        let ctx = eframe::egui::Context::default();
        let mut p = Pictures::new(dir.path());
        // Room for three of them.
        p.keep = 3 * 100 * 100 * 4;
        let ready = |p: &mut Pictures, i: usize| {
            for _ in 0..500 {
                p.begin_frame(&ctx);
                if matches!(p.get(&ctx, &format!("{i}.png")), Picture::Ready(_)) {
                    return;
                }
                std::thread::sleep(Duration::from_millis(5));
            }
            panic!("{i} was never read");
        };
        for i in 0..6 {
            ready(&mut p, i);
        }
        p.begin_frame(&ctx);
        assert_eq!(p.in_memory(), 3);
        // The oldest is read again when it comes back into sight.
        ready(&mut p, 0);
        // What is drawn all the time stays, even if it is too much.
        for _ in 0..200 {
            p.begin_frame(&ctx);
            for i in 0..6 {
                p.get(&ctx, &format!("{i}.png"));
            }
            std::thread::sleep(Duration::from_millis(5));
        }
        p.begin_frame(&ctx);
        assert_eq!(p.in_memory(), 6);
    }

    #[test]
    fn missing_picture_says_so_and_comes_back() {
        let mut d = new_map(&[]);
        paste(&mut d);
        wait_for(&mut d, "the picture", |d| !painted(d).is_empty());
        let file = d.dir.path().join("Pictures/Picture.png");
        let focus = |d: &mut TestApp| {
            for on in [false, true] {
                d.h.input_mut().focused = on;
                d.h.run_steps(2);
            }
        };
        std::fs::remove_file(&file).unwrap();
        focus(&mut d);
        wait_for(&mut d, "the message", |d| says(d, "Picture not found: Picture.png"));
        std::fs::write(&file, png(200, 400)).unwrap();
        focus(&mut d);
        wait_for(&mut d, "the new picture", |d| !painted(d).is_empty());
        // Another shape than before: it is not stretched, and it stays inside the card.
        let (place, card) = (painted(&d)[0], screen(&d, 0));
        assert!((place.height() / place.width() - 2.0).abs() < 0.02, "{place:?}");
        assert!(card.expand(1.0).contains_rect(place));
    }

    #[test]
    fn pulled_picture_keeps_its_shape() {
        let mut d = new_map(&[]);
        paste(&mut d);
        let before = d.canvas_view().canvas.nodes[0].rect();
        for by in [vec2(90.0, 0.0), vec2(0.0, 45.0), vec2(-500.0, -500.0)] {
            let from = screen(&d, 0).right_bottom();
            let to: Pos2 = from + by;
            d.drag((from.x, from.y), (to.x, to.y));
            let r = d.canvas_view().canvas.nodes[0].rect();
            assert_eq!(r.min, before.min);
            assert!((r.width() / r.height() - 2.0).abs() < 0.01, "{by:?} {r:?}");
        }
        assert!((d.canvas_view().canvas.nodes[0].width - 64.0).abs() < 0.1);
    }

    #[test]
    fn double_click_looks_closer() {
        let mut d = new_map(&[]);
        paste(&mut d);
        let at = screen(&d, 0).center();
        d.click_at((900.0, 650.0));
        d.h.run_steps(40);
        d.double_click((at.x, at.y));
        assert_eq!(d.app().open_rel_name(), Some("Untitled map.board"));
        assert_eq!(d.app().status, None);
        let r = screen(&d, 0);
        assert!(MAP.contains_rect(r) && r.width() > 800.0, "{r:?}");
        assert!((r.center() - MAP.center()).abs().max_elem() < 1.0);
        // It is no text: the text tool leaves it alone.
        d.press(NONE, Key::T);
        d.click_at((MAP.center().x, MAP.center().y));
        d.h.run_steps(2);
        assert_eq!((d.canvas_view().editing, cards(&d).len()), (None, 1));
    }

    #[test]
    fn folder_of_the_pictures_stays_out_of_the_lists() {
        let mut d = new_map(&[("Game/a.md", "")]);
        d.h.state_mut().settings.folders_open = true;
        // One that the user has just made is for the user.
        std::fs::create_dir(d.dir.path().join("Pictures")).unwrap();
        d.h.state_mut().apply(Action::CreateNamed("y".into()));
        d.h.run_steps(5);
        assert!(d.h.query_by_label("Pictures").is_some());
        d.h.state_mut().apply(Action::Open("Untitled map.board".into()));
        d.h.run_steps(5);
        paste(&mut d);
        d.wait_autosave();
        assert!(d.h.query_by_label("Game").is_some());
        assert!(d.h.query_by_label("Pictures").is_none());
        assert!(d.h.query_by_label("No notes on this map yet.").is_some());
        // With a note in it, it is a folder like any other.
        std::fs::write(d.dir.path().join("Pictures/note.md"), "").unwrap();
        d.h.state_mut().apply(Action::CreateNamed("x".into()));
        d.h.run_steps(5);
        assert!(d.h.query_by_label("Pictures").is_some());
    }

    #[test]
    fn folder_is_found_in_the_other_language() {
        let mut d = new_map(&[]);
        paste(&mut d);
        d.wait_autosave();
        d.h.state_mut().settings.lang = Lang::Turkish;
        paste(&mut d);
        assert_eq!(cards(&d), ["Pictures/Picture.png", "Pictures/Resim.png"]);
        let mut d = new_map(&[]);
        d.h.state_mut().settings.lang = Lang::Turkish;
        paste(&mut d);
        assert_eq!(cards(&d), ["Resimler/Resim.png"]);
        assert!(Path::new(&d.dir.path().join("Resimler/Resim.png")).exists());
    }

    #[test]
    fn dragged_files_show_where_they_can_go() {
        let mut d = new_map(&[]);
        assert!(!says(&d, "Drop the picture here"));
        d.h.input_mut().hovered_files = vec![Default::default()];
        d.h.run_steps(2);
        assert!(says(&d, "Drop the picture here"));
        d.h.input_mut().hovered_files.clear();
        d.h.run_steps(2);
        assert!(!says(&d, "Drop the picture here"));
        assert!(matches!(d.app().open, OpenDoc::Canvas(_)));
    }
}
