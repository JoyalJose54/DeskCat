"""Builds the embedded assets for the Rust Desk Cat from draw_cat.py (same art as the Python version)."""
import os, sys, shutil, json
from PIL import Image
sys.path.insert(0, os.path.dirname(__file__))
import draw_cat as dc

OUT = os.path.join(os.path.dirname(__file__), "..", "assets")
os.makedirs(OUT, exist_ok=True)
ORDER = [("walk", 8), ("run", 6), ("sit", 8), ("happy", 2), ("loaf", 4), ("sleep", 4), ("jump", 3),
         ("stretch", 1), ("hang", 6), ("eat", 2), ("dance", 4), ("swat", 2), ("sulk", 2)]
COLS = 13
for o in dc.OUTFITS:
    dc.OUTFIT = o
    anims = dc.make_anims()
    frames = []
    for name, n in ORDER:
        assert len(anims[name]) == n, (name, len(anims[name]))
        frames += anims[name]
    rows = (len(frames) + COLS - 1) // COLS
    atlas = Image.new("RGBA", (dc.W * COLS, dc.H * rows), (0, 0, 0, 0))
    for i, f in enumerate(frames):
        atlas.alpha_composite(f, ((i % COLS) * dc.W, (i // COLS) * dc.H))
    atlas.save(os.path.join(OUT, f"atlas_{o}.png"), optimize=True)
dc.OUTFIT = "none"
props = {"fish": dc.item_fish(), "parcel": dc.item_parcel(), "note": dc.item_note(), "box": dc.item_box(),
         "laser": dc.item_laser(), "envelope": dc.item_envelope(), "phone": dc.item_phone()}
for k in range(4):
    props[f"yarn_{k}"] = dc.item_yarn(k)
for k, (st, sc_, sit) in enumerate(((0, False, False), (1, False, False), (0, True, False), (0, False, True))):
    props[f"mouse_{k}"] = dc.mouse_frame(st, sc_, sit)
H = ["01100110", "11111111", "11111111", "11111111", "01111110", "00111100", "00011000"]
hp = Image.new("RGBA", (8, 7))
for y, r in enumerate(H):
    for x, c in enumerate(r):
        if c == "1":
            hp.putpixel((x, y), (235, 60, 110, 255) if (x, y) != (1, 1) else (255, 200, 215, 255))
props["heart"] = hp
for n, im in props.items():
    im.save(os.path.join(OUT, f"{n}.png"), optimize=True)
json.dump({"order": ORDER, "cols": COLS, "w": dc.W, "h": dc.H}, open(os.path.join(OUT, "frames.json"), "w"))
# icon (multi-size) from the sitting frame
ic = dc.make_anims()["sit"][0]
ic = ic.crop(ic.getbbox())
s = max(ic.size)
sq = Image.new("RGBA", (s, s)); sq.alpha_composite(ic, ((s - ic.width) // 2, (s - ic.height) // 2))
sq.resize((256, 256), Image.NEAREST).save(os.path.join(OUT, "icon.ico"),
                                          sizes=[(256, 256), (64, 64), (48, 48), (32, 32), (16, 16)])
print("assets ok")
