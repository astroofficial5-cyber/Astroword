"""A right-to-left book page with a note in each language and a verse in two places: the note's own
language decides its direction, and a verse takes the body's size wherever it lands."""
import json, os, socket, subprocess, sys, time, pathlib

shots = pathlib.Path(sys.argv[1]); out = pathlib.Path("/tmp/vn")
out.mkdir(parents=True, exist_ok=True); shots.mkdir(parents=True, exist_ok=True)
port = int(os.environ["CONTROL_PORT"]); token = os.environ["CONTROL_TOKEN"]
s = socket.create_connection(("127.0.0.1", port), timeout=90); f = s.makefile("rwb")
rid = [0]; log = []

def raw(method, params):
    rid[0] += 1
    f.write((json.dumps({"id": rid[0], "method": method, "params": params}) + "\n").encode()); f.flush()
    return json.loads(f.readline().decode())

raw("auth", {"token": token})

def ex(cmd, params=None, note=""):
    print("  >", cmd, json.dumps(params or {}, ensure_ascii=False), flush=True)
    r = raw("engine.execute", {"command": cmd, "params": params or {}})
    log.append({"cmd": cmd, "params": params or {}, "note": note, "resp": r})
    print("    <-", json.dumps(r, ensure_ascii=False)[:300], flush=True)
    return r

def pos_of(r):
    return (r.get("result") or {}).get("focus")

def shot(name):
    time.sleep(1.5)
    subprocess.run(["ffmpeg", "-y", "-loglevel", "error", "-f", "x11grab", "-video_size", "1600x1000",
                    "-i", ":99", "-frames:v", "1", str(shots / (name + ".png"))], check=False, timeout=40)

# the book page: 17 x 24 cm, mirrored margins with a gutter, right to left
ex("layout.size", {"name": "17 × 24 cm"})
ex("layout.margins", {"preset": "mirrored", "gutter": 28.35})
ex("layout.sectionRtl", {"value": True})

# the matn, with an Arabic note in it
r1 = ex("text.insert", {"text": "قال المحقق: الإخلاص أصل الدين، وهو إفراد الله بالعبادة.", "paragraphs": True})
pos1 = pos_of(r1)
ex("caret.set", {"pos": pos1})
ex("references.footnote", {"text": "تخريج الحديث: رواه البخاري في كتاب الإيمان، ومسلم في كتاب الإمارة."}, "an Arabic note in a right-to-left book")
# a Latin paragraph in the same book, with an English note in it
r2 = ex("text.insert", {"text": "A Latin paragraph inside the Arabic book, quoting the same hadith.", "paragraphs": True})
pos2 = pos_of(r2)
ex("caret.set", {"pos": pos2})
ex("references.footnote", {"text": "English takhrij: al-Bukhari, Book of Faith."}, "an English note in a right-to-left book")
shot("01-notes-both-languages")

# a verse inside the Latin paragraph: its citation must still read in Arabic order
ex("caret.set", {"pos": pos2})
ex("insert.quranVerse", {"ref": "2:255"}, "a verse inside a left-to-right paragraph")
shot("02-verse-in-a-latin-paragraph")

# a heading, then a verse at its end: the verse is body text, not heading text
ex("caret.docEnd", {})
r3 = ex("text.insert", {"text": "سورة البقرة", "paragraphs": True})
pos3 = pos_of(r3)
ex("caret.set", {"pos": pos3})
ex("select.text", {"text": "سورة البقرة"})
ex("styles.apply", {"style": "Heading 1"}, "the line becomes a heading")
ex("caret.docEnd", {})
ex("insert.quranVerse", {"sura": 112, "ayah": 1}, "a verse typed at the end of the heading")
shot("03-verse-after-a-heading")

ex("file.saveAs", {"path": "/tmp/vn/vn.docx"})
ex("file.exportPdf", {"path": "/tmp/vn/vn.pdf"})
shot("04-exported")
(out / "results.json").write_text(json.dumps(log, ensure_ascii=False, indent=1))
print("done:", len(log), "commands", flush=True)
