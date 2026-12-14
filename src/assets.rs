//! Embedded art and sounds. Sprites are stored at 1x and scaled up (nearest neighbour) at runtime.
use crate::gfx::Img;
use std::collections::HashMap;

pub const FALLBACK_FONT: &[u8] = include_bytes!("../assets/DejaVuSans-Bold.ttf");

pub const OUTFITS: &[(&str, &str)] = &[
    ("auto", "Auto (seasonal)"), ("none", "None"), ("santa", "Santa hat"), ("party", "Party hat"),
    ("crown", "Crown"), ("flower", "Flower"), ("sunglasses", "Sunglasses"), ("bow", "Bow"),
    ("headphones", "Headphones"),
];

fn atlas_bytes(outfit: &str) -> &'static [u8] {
    match outfit {
        "santa" => include_bytes!("../assets/atlas_santa.png"),
        "party" => include_bytes!("../assets/atlas_party.png"),
        "crown" => include_bytes!("../assets/atlas_crown.png"),
        "flower" => include_bytes!("../assets/atlas_flower.png"),
        "sunglasses" => include_bytes!("../assets/atlas_sunglasses.png"),
        "bow" => include_bytes!("../assets/atlas_bow.png"),
        "headphones" => include_bytes!("../assets/atlas_headphones.png"),
        _ => include_bytes!("../assets/atlas_none.png"),
    }
}

/// Same order as tools/build_assets.py
pub const ORDER: &[(&str, usize)] = &[
    ("walk", 8), ("run", 6), ("sit", 8), ("happy", 2), ("loaf", 4), ("sleep", 4), ("jump", 3), ("stretch", 1),
    ("hang", 6), ("eat", 2), ("dance", 4), ("swat", 2), ("sulk", 2),
];
const COLS: i32 = 13;
pub const FW: i32 = 72;
pub const FH: i32 = 56;

pub mod snd {
    pub const MEOW1: &[u8] = include_bytes!("../assets/sounds/meow1.wav");
    pub const MEOW2: &[u8] = include_bytes!("../assets/sounds/meow2.wav");
    pub const MRRP: &[u8] = include_bytes!("../assets/sounds/mrrp.wav");
    pub const HUNGRY: &[u8] = include_bytes!("../assets/sounds/hungry.wav");
    pub const PURR: &[u8] = include_bytes!("../assets/sounds/purr.wav");
    pub const CRUNCH: &[u8] = include_bytes!("../assets/sounds/crunch.wav");
    pub const HISS: &[u8] = include_bytes!("../assets/sounds/hiss.wav");
}

pub struct Anim {
    pub right: Vec<Img>,
    pub left: Vec<Img>,
}

pub struct Sprites {
    pub sc: i32,
    pub fw: i32,
    pub fh: i32,
    pub anims: HashMap<&'static str, Anim>,
    pub heart: Img,
    pub fish: Img,
    pub parcel: Img,
    pub note: Img,
    pub box_: Img,
    pub laser: Img,
    pub envelope: Img,
    pub phone: Img,
    pub yarn: Vec<Img>,
    pub mouse: Vec<(Img, Img)>, // (facing right, facing left)
}

fn prop(bytes: &[u8], sc: i32) -> Img { Img::from_png(bytes).scaled(sc) }

impl Sprites {
    pub fn load(outfit: &str, sc: i32) -> Sprites {
        let atlas = Img::from_png(atlas_bytes(outfit));
        let mut anims = HashMap::new();
        let mut idx = 0;
        for (name, n) in ORDER {
            let mut right = vec![];
            for _ in 0..*n {
                let (cx, cy) = (idx % COLS, idx / COLS);
                right.push(atlas.sub(cx * FW, cy * FH, FW, FH).scaled(sc));
                idx += 1;
            }
            let left = right.iter().map(|i| i.flipped()).collect();
            anims.insert(*name, Anim { right, left });
        }
        let mouse_bytes: [&[u8]; 4] = [
            include_bytes!("../assets/mouse_0.png"), include_bytes!("../assets/mouse_1.png"),
            include_bytes!("../assets/mouse_2.png"), include_bytes!("../assets/mouse_3.png"),
        ];
        let yarn_bytes: [&[u8]; 4] = [
            include_bytes!("../assets/yarn_0.png"), include_bytes!("../assets/yarn_1.png"),
            include_bytes!("../assets/yarn_2.png"), include_bytes!("../assets/yarn_3.png"),
        ];
        Sprites {
            sc,
            fw: FW * sc,
            fh: FH * sc,
            anims,
            heart: prop(include_bytes!("../assets/heart.png"), 3),
            fish: prop(include_bytes!("../assets/fish.png"), sc),
            parcel: prop(include_bytes!("../assets/parcel.png"), sc),
            note: prop(include_bytes!("../assets/note.png"), sc),
            box_: prop(include_bytes!("../assets/box.png"), sc),
            laser: prop(include_bytes!("../assets/laser.png"), sc),
            envelope: prop(include_bytes!("../assets/envelope.png"), sc),
            phone: prop(include_bytes!("../assets/phone.png"), sc),
            yarn: yarn_bytes.iter().map(|b| prop(b, sc)).collect(),
            mouse: mouse_bytes.iter().map(|b| { let i = prop(b, sc); let l = i.flipped(); (i, l) }).collect(),
        }
    }

    pub fn frame(&self, anim: &str, idx: usize, dir: i32) -> &Img {
        let a = self.anims.get(anim).unwrap_or_else(|| &self.anims["sit"]);
        let v = if dir >= 0 { &a.right } else { &a.left };
        &v[idx % v.len()]
    }

    pub fn count(&self, anim: &str) -> usize { self.anims.get(anim).map(|a| a.right.len()).unwrap_or(1) }
}
