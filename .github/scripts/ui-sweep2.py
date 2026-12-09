"""Second pass of the UI sweep: run each command that the first pass could not judge, with the
input and the document state it needs. One fresh document per command; a photo after each."""
import json, os, socket, subprocess, sys, time, pathlib

shots = pathlib.Path(sys.argv[1]); out = pathlib.Path("/tmp/sweep2"); out.mkdir(exist_ok=True)
port = int(os.environ["CONTROL_PORT"]); token = os.environ["CONTROL_TOKEN"]
s = socket.create_connection(("127.0.0.1", port), timeout=45); f = s.makefile("rwb")
rid = [0]
def raw(method, params):
    rid[0] += 1
    f.write((json.dumps({"id": rid[0], "method": method, "params": params}) + "\n").encode()); f.flush()
    return json.loads(f.readline().decode())
raw("auth", {"token": token})
def ex(cmd, params=None):
    print("  >", cmd, flush=True)
    return raw("engine.execute", {"command": cmd, "params": params or {}})
def shot(name):
    time.sleep(0.8)
    subprocess.run(["ffmpeg", "-y", "-loglevel", "error", "-f", "x11grab", "-video_size", "1600x1000",
                    "-i", ":99", "-frames:v", "1", str(shots / f"{name}.png")], check=False, timeout=20)

subprocess.run(["ffmpeg", "-y", "-loglevel", "error", "-f", "lavfi", "-i", "color=c=red:s=200x120",
                "-frames:v", "1", "/tmp/test.png"], check=False)
os.makedirs("/tmp/tpl", exist_ok=True)
open("/tmp/in.txt", "w").write("text from a file\nsecond line\n")
open("/tmp/rev.txt", "w").write("Hello there world. This is a changed test.\nSecond paragraph here.\n")
CH = {"type": "column", "data": {"categories": ["a", "b", "c"], "series": [{"name": "s1", "values": [1, 2, 3]}]}}
TXT = "Hello world. This is a test.\nSecond paragraph here.\nThird paragraph."

def text(): return [("text.insert", {"text": TXT, "paragraphs": True}), ("select.all", {})]
def caret(): return [("text.insert", {"text": TXT, "paragraphs": True})]
def pic(): return [("insert.picture", {"path": "/tmp/test.png"}), ("select.objects", {"index": 0})]
def shape(): return [("insert.shape", {"kind": "rectangle"}), ("select.objects", {"index": 0})]
def tbox(): return [("insert.textBox", {"text": "box"}), ("select.objects", {"index": 0})]
def chart(): return [("insert.chart", CH), ("select.objects", {"index": 0})]
def smart(): return [("insert.smartArt", {"layout": "process", "items": ["a", "b", "c"]}), ("select.objects", {"index": 0})]
def table(): return [("insert.table", {"rows": 3, "cols": 3})]
def two(): return [("insert.shape", {"kind": "rectangle"}), ("insert.shape", {"kind": "ellipse"}),
                   ("select.objects", {"index": 0}), ("select.addObject", {"index": 1})]
def outline(): return caret() + [("view.outline", {})]
def mail(): return [("mailings.recipients", {"csv": "name,city\nAli,Cairo\nOmar,Giza"})]
def hf(): return [("insert.editHeader", {"page": 0})]
def lst(): return [("text.insert", {"text": "one\ntwo\nthree", "paragraphs": True}), ("select.all", {}), ("list.multilevelPreset", {"preset": "article"})]
def saved(): return caret() + [("file.saveAs", {"path": "/tmp/saved.docx"})]
def field(): return [("insert.field", {"instr": "DATE"})]
def comment(): return caret() + [("select.all", {}), ("review.newComment", {"text": "note"})]

PLAN = {
 "arrange.align": (pic, {"value": "center"}), "arrange.bringForward": (pic, {}), "arrange.group": (two, {}),
 "arrange.position": (pic, {"preset": "topLeft"}), "arrange.rotate": (pic, {"direction": "right"}),
 "arrange.rotation": (pic, {"degrees": 45}), "arrange.sendBackward": (pic, {}), "arrange.wrap": (pic, {"wrap": "square"}),
 "chart.dataLabels": (chart, {"on": True}), "chart.editData": (chart, {"data": {"categories": ["x", "y"], "series": [{"name": "n", "values": [5, 6]}]}}),
 "chart.legend": (chart, {"pos": "top"}), "chart.title": (chart, {"text": "Title"}), "chart.type": (chart, {"type": "pie"}),
 "design.paragraphSpacing": (text, {"value": "compact"}), "design.styleSet": (text, {"name": "lines"}),
 "design.theme": (text, {"name": "Office"}), "design.themeColors": (text, {"name": "Office"}),
 "design.themeFonts": (text, {"heading": "Arial", "body": "Arial"}),
 "draw.replay": (caret, {}),
 "edit.copy": (text, {}), "edit.cut": (text, {}), "edit.findNext": (caret, {"text": "Hello"}), "edit.findPrevious": (caret, {"text": "Hello"}),
 "edit.goBack": (lambda: caret() + [("text.insert", {"text": "more"})], {}),
 "edit.insertSpike": (lambda: text() + [("edit.spike", {})], {}),
 "edit.paste": (lambda: text() + [("edit.copy", {}), ("select.collapse", {"end": True})], {}),
 "edit.pasteMerge": (lambda: text() + [("edit.copy", {}), ("select.collapse", {"end": True})], {}),
 "edit.pasteText": (lambda: text() + [("edit.copy", {}), ("select.collapse", {"end": True})], {"text": "plain"}),
 "edit.repeat": (lambda: caret() + [("text.insert", {"text": "x"})], {}),
 "edit.replace": (caret, {"text": "Hello", "with": "Goodbye"}), "edit.replaceAll": (caret, {"text": "paragraph", "with": "line"}),
 "edit.spike": (text, {}), "edit.undoTo": (caret, {"count": 1}),
 "equation.insertStructure": (caret, {"latex": "\\frac{a}{b}"}), "equation.insertSymbol": (caret, {"char": "α"}),
 "equation.structure": (lambda: [("insert.equation", {"linear": "a/b"})], {"action": "fraction"}),
 "fields.lock": (lambda: field() + [("select.all", {})], {}), "fields.next": (field, {}), "fields.previous": (field, {}),
 "fields.setCode": (lambda: field() + [("select.all", {})], {"code": "TIME"}), "fields.unlock": (lambda: field() + [("select.all", {})], {}),
 "file.autosave": (saved, {}), "file.encrypt": (saved, {"password": "abc123"}), "file.listTemplates": (caret, {"dir": "/tmp/tpl"}),
 "file.newFromTemplate": (lambda: caret() + [("file.saveTemplate", {"path": "/tmp/tpl/t.dotx"})], {"path": "/tmp/tpl/t.dotx"}),
 "file.saveTemplate": (caret, {"path": "/tmp/tpl/t2.dotx"}),
 "format.charStyle": (text, {"style": "Strong"}), "format.color": (text, {"color": "FF0000"}), "format.enclose": (text, {"shape": "circle"}),
 "format.font": (text, {"name": "Arial"}), "format.position": (text, {"points": 3}), "format.scale": (text, {"percent": 150}),
 "format.size": (text, {"size": 20}), "format.spacing": (text, {"points": 2}), "format.underlineColor": (text, {"color": "00AA00"}),
 "hf.next": (hf, {}), "hf.previous": (hf, {}),
 "insert.bookmark": (text, {"name": "bm1"}), "insert.field": (caret, {"instr": "DATE"}), "insert.object": (caret, {"path": "/tmp/test.png"}),
 "insert.symbol": (caret, {"char": "§"}), "insert.textFromFile": (caret, {"path": "/tmp/in.txt"}),
 "layout.fitOnePage": (caret, {}), "layout.size": (caret, {"name": "A4"}),
 "list.define": (text, {"levels": [{"format": "decimal", "text": "%1."}]}), "list.multilevelPreset": (text, {"preset": "headings"}),
 "mailings.editRecipients": (mail, {}), "mailings.filterRecipients": (mail, {"rules": [{"field": "city", "op": "equal", "value": "Cairo"}]}),
 "mailings.findRecipient": (mail, {"text": "Omar"}), "mailings.finish": (lambda: mail() + [("mailings.insertField", {"field": "name"})], {"path": "/tmp/merged.docx"}),
 "mailings.first": (mail, {}), "mailings.goToRecord": (mail, {"record": 2}),
 "mailings.insertField": (mail, {"field": "name"}), "mailings.last": (mail, {}), "mailings.next": (lambda: mail() + [("mailings.preview", {})], {}),
 "mailings.preview": (mail, {}), "mailings.previous": (lambda: mail() + [("mailings.preview", {}), ("mailings.next", {})], {}),
 "mailings.printDocuments": (lambda: mail() + [("mailings.insertField", {"field": "name"})], {"records": "all"}),
 "mailings.recipients": (caret, {"csv": "a,b\n1,2"}), "mailings.sortRecipients": (mail, {"sort": [{"field": "name", "descending": True}]}),
 "object.altText": (pic, {"text": "a red box", "title": "t"}),
 "outline.close": (outline, {}), "outline.collapse": (outline, {}), "outline.expand": (outline, {}), "outline.firstLineOnly": (outline, {"value": True}),
 "outline.level": (outline, {"level": 2}), "outline.moveDown": (outline, {}), "outline.moveUp": (lambda: outline() + [("outline.moveDown", {})], {}),
 "outline.promote": (lambda: outline() + [("outline.demote", {})], {}), "outline.showFormatting": (outline, {"value": True}), "outline.showLevel": (outline, {"level": 1}),
 "para.lineSpacing": (text, {"value": 1.5}), "para.moveDown": (caret, {}), "para.moveUp": (lambda: caret() + [("para.moveDown", {})], {}),
 "para.restartNumbering": (lst, {}), "para.setNumberingValue": (lst, {"value": 5}), "para.style": (text, {"style": "Heading 1"}),
 "picture.altText": (pic, {"text": "red"}), "picture.border": (pic, {"color": "0000FF", "width": 2}), "picture.change": (pic, {"path": "/tmp/test.png"}),
 "picture.color": (pic, {"mode": "grayscale"}), "picture.compress": (pic, {"maxPixels": 100}), "picture.corrections": (pic, {"brightness": 20}),
 "picture.crop": (pic, {"left": 0.1}), "picture.effects": (pic, {"effect": "blur"}), "picture.removeBackground": (pic, {"tolerance": 30}),
 "picture.reset": (pic, {}), "picture.size": (pic, {"width": 100}), "picture.style": (pic, {"style": "rounded"}), "picture.transparency": (pic, {"percent": 30}),
 "references.citation": (caret, {"source": {"tag": "S1", "type": "Book", "title": "T", "author": "A", "year": "2020"}}),
 "references.markCitation": (text, {"entry": "Hello"}), "references.markEntry": (text, {"entry": "Hello"}),
 "review.combine": (caret, {"text": "Hello there world."}), "review.compare": (caret, {"path": "/tmp/rev.txt"}),
 "review.readAloud": (caret, {}), "review.reply": (comment, {"id": 0, "text": "reply"}), "review.resolveComment": (comment, {"id": 0}),
 "select.objects": (pic, {"index": 0}),
 "shape.alignText": (tbox, {"anchor": "ctr"}), "shape.effects": (shape, {"shadow": "outerBottomRight"}), "shape.fill": (shape, {"color": "FFAA00"}),
 "shape.link": (lambda: tbox() + [("insert.textBox", {"text": ""}), ("select.objects", {"index": 0})], {"target": 1}),
 "shape.outline": (shape, {"color": "FF0000", "width": 2}), "shape.textDirection": (tbox, {"dir": "vert"}),
 "smartArt.addShape": (smart, {"text": "d"}), "smartArt.colors": (smart, {"variant": "accent2"}), "smartArt.demote": (smart, {}),
 "smartArt.layout": (smart, {"layout": "cycle"}), "smartArt.promote": (lambda: smart() + [("smartArt.demote", {})], {}), "smartArt.reset": (smart, {}),
 "styles.create": (text, {"name": "MyStyle"}), "styles.delete": (lambda: text() + [("styles.create", {"name": "MyStyle"})], {"style": "MyStyle"}),
 "styles.modify": (text, {"style": "Normal", "chr": {"bold": True}}),
 "table.altText": (table, {"text": "t"}), "table.autofit": (table, {"mode": "contents"}), "table.borders": (table, {"kind": "all"}),
 "table.cellAlign": (table, {"value": "topCenter"}), "table.columnWidth": (table, {"width": 80}), "table.deleteCells": (table, {}),
 "table.deleteColumn": (table, {}), "table.deleteRow": (table, {}), "table.deleteStyle": (table, {}), "table.deleteTable": (table, {}),
 "table.distributeColumns": (table, {}), "table.distributeRows": (table, {}), "table.formula": (table, {"formula": "=SUM(ABOVE)"}),
 "table.insertColumnLeft": (table, {}), "table.insertColumnRight": (table, {}), "table.insertRowAbove": (table, {}), "table.insertRowBelow": (table, {}),
 "table.look": (table, {"headerRow": True}), "table.merge": (lambda: table() + [("table.selectRow", {})], {}), "table.newStyle": (table, {"name": "TS1"}),
 "table.properties": (table, {"align": "center"}), "table.repeatHeader": (table, {}), "table.rowHeight": (table, {"height": 30}), "table.rtl": (table, {"value": True}),
 "table.selectCell": (table, {}), "table.selectColumn": (table, {}), "table.selectRow": (table, {}), "table.selectTable": (table, {}),
 "table.shading": (table, {"color": "FFFF00"}), "table.sort": (table, {"column": 0}), "table.split": (table, {"columns": 2}),
 "table.splitTable": (lambda: table() + [("table.insertRowBelow", {})], {}), "table.style": (table, {"style": "Table Grid"}),
 "table.textDirection": (table, {"value": "down"}), "table.toText": (table, {"separator": "tab"}),
 "text.insert": (caret, {"text": "typed text"}), "view.readColumnWidth": (lambda: [("view.readMode", {})], {"value": "narrow"}),
 "view.readPageColor": (lambda: [("view.readMode", {})], {"value": "sepia"}),
 "view.sideBySide": (lambda: [("file.new", {})], {"value": True}), "view.syncScroll": (lambda: [("file.new", {})], {"value": True}),
 "wordArt.style": (tbox, {"style": "outlined"}), "wordArt.transform": (tbox, {"preset": "textArchUp"}),
}

def first_of(cmd, key, default):
    r = ex(cmd)
    res = r.get("result")
    def walk(x):
        if isinstance(x, list) and x:
            y = x[0]
            return y if isinstance(y, str) else (y.get(key) or y.get("name") or y.get("id")) if isinstance(y, dict) else None
        if isinstance(x, dict):
            for v in x.values():
                w = walk(v)
                if w: return w
        return None
    return walk(res) or default

LONG = "\n".join(f"Line number {i} of a long document." for i in range(130))
def heads(): return [("text.insert", {"text": "Alpha\nBeta\nGamma", "paragraphs": True}), ("select.all", {}), ("para.style", {"style": "Heading 1"}), ("view.outline", {}), ("select.text", {"text": "Alpha"})]
def first_word(): return [("text.insert", {"text": "Alpha\nBeta\nGamma", "paragraphs": True}), ("select.text", {"text": "Alpha"})]
def numbered():
    return [("text.insert", {"text": "one\ntwo\nthree", "paragraphs": True}), ("select.all", {}), ("para.numbering", {"kind": "numbered"})]
def two_wrapped():
    return [("insert.shape", {"kind": "rectangle"}), ("select.objects", {"index": 0}), ("arrange.wrap", {"wrap": "square"}),
            ("insert.shape", {"kind": "ellipse"}), ("select.objects", {"index": 1}), ("arrange.wrap", {"wrap": "square"}),
            ("select.objects", {"index": 0}), ("select.addObject", {"index": 1})]
def ink(): return [("draw.stroke", {"page": 1, "points": [[50, 50], [120, 90], [200, 60]]})]
def two_boxes(): return [("insert.textBox", {"text": "first"}), ("insert.textBox", {"text": ""}), ("select.objects", {"index": 0})]

FIX = {
 "arrange.group": (two_wrapped, {}),
 "design.theme": (text, lambda: {"name": first_of("design.themes", "name", "Office")}),
 "design.themeColors": (text, lambda: {"name": first_of("design.themes", "name", "Office")}),
 "draw.replay": (ink, {}),
 "equation.structure": (lambda: [("insert.equation", {"linear": "a/b"})], lambda: {"action": first_of("equation.structureActions", "id", "fraction")}),
 "format.enclose": (first_word, {"shape": "circle"}),
 "insert.object": (caret, {"path": "/tmp/in.txt"}),
 "layout.fitOnePage": (lambda: [("text.insert", {"text": LONG, "paragraphs": True})], {}),
 "outline.moveDown": (heads, {}), "outline.moveUp": (lambda: heads() + [("select.text", {"text": "Beta"})], {}),
 "outline.promote": (lambda: heads() + [("select.text", {"text": "Beta"}), ("outline.demote", {})], {}),
 "para.moveDown": (first_word, {}), "para.moveUp": (lambda: first_word() + [("select.text", {"text": "Beta"})], {}),
 "para.restartNumbering": (numbered, {}), "para.setNumberingValue": (numbered, {"value": 5}),
 "shape.effects": (shape, {"shadow": {"color": "000000", "blur": 4, "distance": 3, "angle": 45}}),
 "shape.link": (two_boxes, {"target": 1}),
}
ONLY = [s for s in os.environ.get("SWEEP2_ONLY", "").split(",") if s]
if ONLY:
    PLAN = {k: FIX[k] for k in ONLY if k in FIX}
rows = []
order = sorted(PLAN, key=lambda k: k.startswith("file."))
order = order[int(os.environ.get("SWEEP2_FROM", "0")):]
FROM = int(os.environ.get("SWEEP2_FROM", "0"))
for n, cid in enumerate(order, start=FROM):
    setup, params = PLAN[cid]
    rec = {"id": cid, "params": params, "setup": []}
    try:
        ex("file.new")
        for c, p in setup():
            p = p() if callable(p) else p
            r = ex(c, p); rec["setup"].append({"c": c, "ok": r.get("ok"), "err": r.get("error")})
        params = params() if callable(params) else params
        rec["params"] = params
        r = ex(cid, params)
        rec.update(ok=r.get("ok"), error=r.get("error"),
                   result=json.dumps(r.get("result"), ensure_ascii=False)[:500] if r.get("result") is not None else None)
        st = raw("ui.inspect", {})
        rec["window_alive"] = bool(st.get("ok"))
        shot(f"s2-{n:03d}-{cid}")
    except Exception as exc:
        rec.update(ok=False, error=f"control channel failed: {exc}")
        rows.append(rec); print("channel died at", cid); break
    rows.append(rec)
    print(n, cid, rec.get("ok"), (rec.get("error") or "")[:80], flush=True)
    (out / ("sweep2-fix.json" if ONLY else "sweep2-from-%d.json" % int(os.environ.get("SWEEP2_FROM", "0")))).write_text(json.dumps(rows, indent=2, ensure_ascii=False))
    if not rec["window_alive"]:
        print("window stopped after", cid)
        break
(out / ("sweep2-fix.json" if ONLY else "sweep2-from-%d.json" % int(os.environ.get("SWEEP2_FROM", "0")))).write_text(json.dumps(rows, indent=2, ensure_ascii=False))
print("rows", len(rows), "ok", sum(1 for r in rows if r.get("ok")))
