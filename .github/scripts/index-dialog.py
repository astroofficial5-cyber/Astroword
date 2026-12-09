"""Photograph the two index dialogs: the Index: list carries the untyped index and the four
type names an Arabic critical edition prints, and the type reaches the field."""
import json, os, socket, subprocess, sys, time, pathlib

shots = pathlib.Path(sys.argv[1]); out = pathlib.Path("/tmp/indexdlg")
out.mkdir(parents=True, exist_ok=True); shots.mkdir(parents=True, exist_ok=True)
port = int(os.environ["CONTROL_PORT"]); token = os.environ["CONTROL_TOKEN"]
s = socket.create_connection(("127.0.0.1", port), timeout=90); f = s.makefile("rwb")
rid = [0]; log = []

def raw(method, params):
    rid[0] += 1
    f.write((json.dumps({"id": rid[0], "method": method, "params": params}) + "\n").encode()); f.flush()
    return json.loads(f.readline().decode())

raw("auth", {"token": token})

def ex(cmd, params=None):
    print("  >", cmd, json.dumps(params or {}, ensure_ascii=False), flush=True)
    r = raw("engine.execute", {"command": cmd, "params": params or {}})
    log.append({"cmd": cmd, "params": params or {}, "resp": r})
    print("    <-", json.dumps(r, ensure_ascii=False)[:300], flush=True)
    return r

def shot(name):
    time.sleep(1.5)
    subprocess.run(["ffmpeg", "-y", "-loglevel", "error", "-f", "x11grab", "-video_size", "1600x1000",
                    "-i", ":99", "-frames:v", "1", str(shots / (name + ".png"))], check=False, timeout=40)

def dump(name, method="ui.accessTree"):
    r = raw(method, {})
    (out / (name + ".json")).write_text(json.dumps(r, ensure_ascii=False, indent=1))
    return r

ex("text.insert", {"text": "قال المحقق: الإخلاص أصل الدين، وهو إفراد الله بالعبادة.", "paragraphs": True})
ex("select.text", {"text": "الإخلاص"})
ex("references.index", {})                      # opens the Insert Index dialog
shot("01-index-dialog")
tree = dump("index-dialog-tree")
print("    tree has", len(json.dumps(tree)), "bytes", flush=True)
dump("index-dialog-inspect", "ui.inspect")
ex("references.index", {"kind": "ayah", "headings": True})   # OK with آيات picked
shot("02-index-inserted")
ex("select.text", {"text": "الإخلاص"})
ex("references.markEntry", {})                  # opens the Mark Index Entry dialog
shot("03-mark-entry-dialog")
dump("mark-entry-tree")
ex("caret.docEnd", {})
ex("references.markEntry", {"entry": "البخاري", "kind": "hadith"})
(out / "results.json").write_text(json.dumps(log, ensure_ascii=False, indent=1))
print("done", flush=True)
