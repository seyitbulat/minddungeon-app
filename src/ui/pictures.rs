//! The pictures of the open folder that are in memory. They are read in the background, so a map
//! with large photos opens at once.
use crate::core::picture::{MOST_BYTES, Pixels, decode};
use eframe::egui::{ColorImage, Context, TextureFilter, TextureHandle, TextureOptions};
use std::collections::HashMap;
use std::panic::{AssertUnwindSafe, catch_unwind};
use std::path::{Path, PathBuf};
use std::sync::mpsc::{Receiver, Sender, channel};
use std::time::SystemTime;

/// Points on the longer side that are kept. Enough to fill a large screen.
const LONGEST: u32 = 2048;

/// Takes paths, and gives them back with what was read.
type Reader = (Sender<String>, Receiver<(String, Option<Pixels>)>);
const KEEP: usize = 200_000_000;

pub enum Picture {
    /// Being read. It appears by itself.
    Loading,
    Ready(TextureHandle),
    /// Gone, or not a picture.
    Broken,
}

struct Slot {
    picture: Picture,
    /// When the file was changed, to notice that it was changed again.
    changed: Option<SystemTime>,
    /// The frame it was last drawn in.
    seen: u64,
}

pub struct Pictures {
    root: PathBuf,
    slots: HashMap<String, Slot>,
    frame: u64,
    /// Bytes of pictures that stay in memory although they are out of sight.
    pub keep: usize,
    /// The thread that reads files, started with the first picture. It ends with this value.
    reader: Option<Reader>,
}

impl Pictures {
    pub fn new(root: &Path) -> Self {
        Self { root: root.to_owned(), slots: HashMap::new(), frame: 0, keep: KEEP, reader: None }
    }

    /// Takes in what was read since the last frame and lets go of what nobody looks at. Called
    /// once per frame, before anything is drawn.
    pub fn begin_frame(&mut self, ctx: &Context) {
        self.frame += 1;
        while let Some((rel, pixels)) =
            self.reader.as_ref().and_then(|(_, done)| done.try_recv().ok())
        {
            let Some(slot) = self.slots.get_mut(&rel) else { continue };
            slot.picture = pixels.map_or(Picture::Broken, |p| {
                let image = ColorImage::from_rgba_unmultiplied([p.width, p.height], &p.rgba);
                // Without the smaller copies a photo flickers when the map is zoomed out.
                let options = TextureOptions {
                    mipmap_mode: Some(TextureFilter::Linear),
                    ..TextureOptions::LINEAR
                };
                Picture::Ready(ctx.load_texture(&rel, image, options))
            });
        }
        self.shrink();
    }

    fn shrink(&mut self) {
        let bytes = |s: &Slot| match &s.picture {
            Picture::Ready(texture) => texture.byte_size(),
            _ => 0,
        };
        let mut total: usize = self.slots.values().map(bytes).sum();
        while total > self.keep {
            // What was drawn in the last frame is still in sight.
            let hidden = self.slots.iter().filter(|(_, s)| s.seen + 1 < self.frame);
            let oldest = hidden.filter(|(_, s)| bytes(s) > 0).min_by_key(|(_, s)| s.seen);
            let Some(rel) = oldest.map(|(rel, _)| rel.clone()) else { break };
            total -= self.slots.remove(&rel).map_or(0, |s| bytes(&s));
        }
    }

    /// How many pictures are in memory.
    pub fn in_memory(&self) -> usize {
        self.slots.values().filter(|s| matches!(s.picture, Picture::Ready(_))).count()
    }

    /// The picture for a card that is about to be drawn. The first call starts to read the file.
    pub fn get(&mut self, ctx: &Context, rel: &str) -> &Picture {
        if !self.slots.contains_key(rel) {
            let slot = Slot { picture: Picture::Loading, changed: self.changed(rel), seen: 0 };
            self.slots.insert(rel.to_owned(), slot);
            self.read(ctx, rel);
        }
        let frame = self.frame;
        self.slots.get_mut(rel).map_or(&Picture::Broken, |slot| {
            slot.seen = frame;
            &slot.picture
        })
    }

    fn read(&mut self, ctx: &Context, rel: &str) {
        let (jobs, _) = self.reader.get_or_insert_with(|| {
            let (jobs, todo) = channel::<String>();
            let (send, done) = channel();
            let (root, ctx) = (self.root.clone(), ctx.clone());
            std::thread::spawn(move || {
                for rel in todo {
                    // A decoder that stumbles over an odd file must not take the thread with it:
                    // the other pictures would stay "loading" for good.
                    let read = || {
                        let path = root.join(&rel);
                        if std::fs::metadata(&path).ok()?.len() > MOST_BYTES {
                            return None;
                        }
                        decode(&std::fs::read(path).ok()?, LONGEST)
                    };
                    let pixels = catch_unwind(AssertUnwindSafe(read)).ok().flatten();
                    if send.send((rel, pixels)).is_err() {
                        return;
                    }
                    ctx.request_repaint();
                }
            });
            (jobs, done)
        });
        // Without the thread the card would say "loading" for good.
        if jobs.send(rel.to_owned()).is_err()
            && let Some(slot) = self.slots.get_mut(rel)
        {
            slot.picture = Picture::Broken;
        }
    }

    fn changed(&self, rel: &str) -> Option<SystemTime> {
        std::fs::metadata(self.root.join(rel)).and_then(|m| m.modified()).ok()
    }

    /// Forgets the pictures whose files were changed, removed or brought back outside.
    pub fn refresh(&mut self) {
        let stale: Vec<String> = self
            .slots
            .iter()
            .filter(|(rel, slot)| self.changed(rel) != slot.changed)
            .map(|(rel, _)| rel.clone())
            .collect();
        for rel in stale {
            self.slots.remove(&rel);
        }
    }
}
