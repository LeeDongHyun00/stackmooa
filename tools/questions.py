"""Puts the question of criteria/jury.md into every packet, one role each, in the order of the key. python questions.py <folder of the packets> <key file> [number of the first role, from 1]"""
import json, os, re, sys
from pathlib import Path

packets, key_file, first = Path(sys.argv[1]).resolve(), Path(sys.argv[2]), int(sys.argv[3]) if len(sys.argv) > 3 else 1
paper = (Path(__file__).parent.parent / "criteria/jury.md").read_text(encoding="utf8")
quoted = paper.split("## The text")[1].split("\n## ")[0]
text = "\n".join(line[2:] if line.startswith("> ") else "" for line in quoted.splitlines() if line.startswith(">")).strip()
if "{who}" not in text or "{folder}" not in text:
    sys.exit("the text of jury.md has no {who} or {folder}")
roles = re.findall(r"^\| ((?:an?|the) [^|]+?) \|", paper.split("## The eight")[1].split("\n## ")[0], re.M)
roles.append(re.search(r"A ninth, if needed: (.+)\.", paper)[1])
MOTION = "1 to 9; scene 9 shows movement: six moments of one part of the calm day, 0.3 seconds apart, to be read from left to right and then down"
for number, name in enumerate(json.loads(key_file.read_text())):
    file = packets / name / "question.txt"
    if file.exists():
        continue
    scenes = MOTION if (packets / name / "9-both.png").exists() else "1 to 8"
    said = text.replace("{who}", roles[first - 1 + number]).replace("{folder}", (packets / name).as_posix()).replace("{scenes}", scenes)
    file.write_text(said + "\n", encoding="utf8")
    os.utime(file, (1_700_000_000,) * 2)
    print(name, "|", roles[first - 1 + number])
