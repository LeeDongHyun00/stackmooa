"""Packets for a jury. python packets.py <pictures of the old version> <pictures of the new version> <folder for the packets> <key file> <how many>
Pictures with the same name belong together; the order is given in <old>/order.txt, one name per line. The key must not lie in the folder of the packets."""
import json, os, secrets, sys
from pathlib import Path
import numpy as np
from PIL import Image

old, new, out, key_file, count = Path(sys.argv[1]), Path(sys.argv[2]), Path(sys.argv[3]), Path(sys.argv[4]), int(sys.argv[5])
if out.resolve() in key_file.resolve().parents:
    sys.exit("the key would lie among the packets")
names = (old / "order.txt").read_text(encoding="utf8").split()
GAP, SAME_TIME, SPECKLED = 24, 1_700_000_000, 0.05
key = json.loads(key_file.read_text()) if key_file.exists() else {}


def clean(path):
    """Only the pixels: no metadata survives. One in twenty gets one step lighter or darker, which nobody sees:
    otherwise a checksum tells a juror which scenes are the same, and the juror stops looking."""
    with Image.open(path) as picture:
        pixels = np.array(picture.convert("RGB"), dtype=np.int16)
    dice = np.random.default_rng(secrets.randbits(128))
    steps = dice.choice(np.array([-1, 1], dtype=np.int16), size=pixels.shape) * (dice.random(pixels.shape[:2] + (1,)) < SPECKLED)
    return Image.fromarray(np.clip(pixels + steps, 0, 255).astype(np.uint8), "RGB")


for _ in range(count):
    name = secrets.token_hex(4)
    folder = out / name
    folder.mkdir(parents=True)
    is_new_left = secrets.randbelow(2) == 0
    for number, scene in enumerate(names, 1):
        left, right = (clean(side / f"{scene}.png") for side in ((new, old) if is_new_left else (old, new)))
        if left.size != right.size:
            sys.exit(f"{scene}: the sizes differ")
        both = Image.new("RGB", (left.width * 2 + GAP, left.height), "#808080")
        both.paste(left, (0, 0))
        both.paste(right, (left.width + GAP, 0))
        for kind, picture in (("left", left), ("right", right), ("both", both)):
            file = folder / f"{number}-{kind}.png"
            picture.save(file)
            os.utime(file, (SAME_TIME, SAME_TIME))
    os.utime(folder, (SAME_TIME, SAME_TIME))
    key[name] = "left" if is_new_left else "right"
    print(name)
key_file.write_text(json.dumps(key, indent=1))
