"""Packets for a jury on a way that has nothing before it (criteria/jury.md, last part).
python way.py <pictures> <folder for the packets> <key file> [numbers of the roles, e.g. 1 2 5 8; without them all eight]
<pictures> holds ko-light, ko-dark, en-light and en-dark, each with the same files, named 01.png, 02.png, 04b.png and so on.
Half of the packets are Korean. Which ones, and light or dark, is drawn. The key must not lie among the packets."""
import json, os, re, secrets, sys
from pathlib import Path
from PIL import Image

pictures, out, key_file = Path(sys.argv[1]), Path(sys.argv[2]).resolve(), Path(sys.argv[3])
if out in key_file.resolve().parents:
    sys.exit("the key would lie among the packets")
part = (Path(__file__).parent.parent / "criteria/jury.md").read_text(encoding="utf8").split("## A way that has nothing before it")[1]
quoted = part.split("### The question\n")[1].split("\n### ")[0]
text = "\n".join(line[2:] for line in quoted.splitlines() if line.startswith(">")).strip()
roles = re.findall(r"^\| ((?:an?|the) [^|]+?) \|", part.split("### The eight\n")[1].split("\n### ")[0], re.M)
if len(roles) != 8 or any(text.count(field) != 1 for field in ("{who}", "{folder}", "{pictures}")):
    sys.exit("jury.md has not eight roles, or its question lacks {who}, {folder} or {pictures}")
chosen = [int(number) for number in sys.argv[4:]] or list(range(1, 9))
looks = [f"{language}-{theme}" for language in ("ko", "en") for theme in ("light", "dark")]
names = sorted(file.name for file in (pictures / looks[0]).glob("*.png"))
if not names or any(not re.fullmatch(r"\d\d[a-z]?\.png", name) for name in names):
    sys.exit("pictures are called 01.png, 02.png, 04b.png")
for look in looks:
    if sorted(file.name for file in (pictures / look).glob("*.png")) != names:
        sys.exit(f"{look} has other pictures than {looks[0]}")
key = json.loads(key_file.read_text()) if key_file.exists() else {}
SAME_TIME = (1_700_000_000,) * 2
languages = ["ko", "en"] * (len(chosen) // 2) + (["ko", "en"][secrets.randbelow(2) :][:1] if len(chosen) % 2 else [])
secrets.SystemRandom().shuffle(languages)
for number, language in zip(chosen, languages):
    name, theme = secrets.token_hex(4), secrets.choice(("light", "dark"))
    folder = out / name
    folder.mkdir(parents=True)
    for picture in names:
        with Image.open(pictures / f"{language}-{theme}" / picture) as source:
            Image.frombytes("RGB", source.size, source.convert("RGB").tobytes()).save(folder / picture)
        os.utime(folder / picture, SAME_TIME)
    said = text.replace("{who}", roles[number - 1]).replace("{folder}", folder.as_posix()).replace("{pictures}", ", ".join(f"`{one}`" for one in names))
    (folder / "question.txt").write_text(said + "\n", encoding="utf8")
    os.utime(folder / "question.txt", SAME_TIME)
    os.utime(folder, SAME_TIME)
    key[name] = {"role": roles[number - 1], "language": language, "theme": theme}
    key_file.write_text(json.dumps(key, indent=1, ensure_ascii=False), encoding="utf8")
    print(name, "|", roles[number - 1])
