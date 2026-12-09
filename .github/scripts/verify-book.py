"""One page of an Arabic critical edition, end to end: 17 x 24 cm, mirrored margins with a
gutter, an inserted verse, three note streams, the four indexes, and a PDF of the result.
Every command's answer is written to /tmp/book/results.json, with a photo after each step."""
import json, os, socket, subprocess, sys, time, pathlib

shots = pathlib.Path(sys.argv[1]); out = pathlib.Path("/tmp/book"); out.mkdir(exist_ok=True)
shots.mkdir(parents=True, exist_ok=True)
port = int(os.environ["CONTROL_PORT"]); token = os.environ["CONTROL_TOKEN"]
s = socket.create_connection(("127.0.0.1", port), timeout=90); f = s.makefile("rwb")
rid = [0]; results = []

def raw(method, params):
    rid[0] += 1
    f.write((json.dumps({"id": rid[0], "method": method, "params": params}) + "\n").encode()); f.flush()
    return json.loads(f.readline().decode())

raw("auth", {"token": token})

def ex(cmd, params=None, note=""):
    print("  >", cmd, json.dumps(params or {}, ensure_ascii=False), flush=True)
    r = raw("engine.execute", {"command": cmd, "params": params or {}})
    results.append({"cmd": cmd, "params": params or {}, "note": note, "resp": r})
    print("    <-", json.dumps(r, ensure_ascii=False)[:400], flush=True)
    return r

def shot(name):
    time.sleep(1.2)
    subprocess.run(["ffmpeg", "-y", "-loglevel", "error", "-f", "x11grab", "-video_size", "1600x1000",
                    "-i", ":99", "-frames:v", "1", str(shots / (name + ".png"))], check=False, timeout=40)

MATN1 = ("قال المحقق: الحمد لله الذي أنزل القرآن هداية للناس، والصلاة والسلام على "
         "خير خلقه محمد بن عبد الله، أما بعد فهذا متن مختصر في التوحيد، حررته على "
         "ما ذكره أهل العلم، وجعلت له حواشي ثلاثا: شرحا للمحقق، وتخريجا للحديث، "
         "وفروقا بين النسخ.")
MATN2 = ("وقال المصنف رحمه الله: الإخلاص أصل الدين، وهو إفراد الله بالعبادة، "
         "وقد أمر الله به في كتابه فقال:")
MATN3 = ("فمن أتى به على وجهه دخل الجنة، وفي الحديث دليل على أن الأعمال "
         "بالنية، وأن القول والعمل لا يصحان إلا بالإخلاص.")

# 1. the book's trim size, from the preset the Size menu lists
ex("layout.size", {"name": "17 × 24 cm"}, "page size: 17x24 preset")
# 2. mirrored margins with a binding gutter
ex("layout.margins", {"preset": "mirrored", "gutter": 28.35}, "mirrored margins + 1 cm gutter")
ex("layout.sectionRtl", {"value": True}, "the section runs right to left: an Arabic book binds on the right")
shot("01-page-setup")

# 3. the matn, then a verse inserted with one command
def pos_of(resp):
    return (resp.get("result") or {}).get("focus")

r1 = ex("text.insert", {"text": MATN1, "paragraphs": True}); pos_a = pos_of(r1)
v1 = ex("insert.quranVerse", {"ref": "2:255"}, "the verse, its citation and the ayat index entry")
r2 = ex("text.insert", {"text": MATN2, "paragraphs": True}); pos_c = pos_of(r2)
v2 = ex("insert.quranVerse", {"sura": 112, "ayah": 1}, "a second verse by sura/ayah")
r3 = ex("text.insert", {"text": MATN3, "paragraphs": True}); pos_e = pos_of(r3)
shot("02-matn-and-verses")

# 4. three note streams: the checker's commentary, the hadith's takhrij, the copies' variants.
# Each note goes into the main text at a place in the matn; the caret then goes back there, since
# inserting a note leaves it inside the new note.
ex("caret.set", {"pos": pos_a}, "back into the matn")
n1 = ex("references.footnote", {"text": "شرح المحقق: الإخلاص إفراد الله بالعبادة، وهو أول ما أمر به النبي صلى الله عليه وسلم."}, "stream 0 note")
ex("caret.set", {"pos": pos_c})
n2 = ex("references.footnote", {"text": "تخريج الحديث: رواه البخاري في كتاب الإيمان، ومسلم في كتاب الإمارة."}, "a note for stream 1")
ex("caret.set", {"pos": pos_e})
n3 = ex("references.footnote", {"text": "فروق النسخ: في نسخة الحرمين: (بالنية)، وفي نسخة الصنعانية: (بالنية والقول)."}, "a note for stream 2")
ex("references.noteStream", {"stream": 1, "id": (n2.get("result") or {}).get("id"), "name": "تخريج الحديث"}, "move that note into stream 1")
ex("references.noteStream", {"stream": 2, "id": (n3.get("result") or {}).get("id"), "name": "فروق النسخ"}, "move that note into stream 2")
shot("03-note-streams")

# 5. the four indexes, from the end of the main text
ex("references.markEntry", {"entry": "الإخلاص", "kind": "topic"})
ex("references.markEntry", {"entry": "البخاري", "kind": "hadith"})
ex("references.markEntry", {"entry": "ابن حجر", "kind": "alam"})
ex("caret.set", {"pos": pos_e}, "back to the main text")
ex("text.pageBreak", {})
for kind, label in (("ayah", "آيات"), ("hadith", "أحاديث"), ("alam", "أعلام"), ("topic", "موضوعات")):
    ex("references.index", {"kind": kind, "headings": True}, "the " + label + " index")
    ex("text.pageBreak", {})
shot("04-indexes")

# 6. the PDF of the book page
ex("file.saveAs", {"path": "/tmp/book/book.docx"}, "the document")
ex("file.exportPdf", {"path": "/tmp/book/book.pdf"}, "PDF at the page's own size")
shot("05-exported")

# 7. the same notes down the outer margin, as the Sunnah editions print the takhrij
ex("layout.noteStyle", {"value": "margin"}, "notes of streams 1+ in the outer margin")
shot("06-margin-notes")
ex("file.exportPdf", {"path": "/tmp/book/book-margin.pdf"}, "PDF with margin notes")

(out / "results.json").write_text(json.dumps(results, ensure_ascii=False, indent=1))
print("done:", len(results), "commands")
