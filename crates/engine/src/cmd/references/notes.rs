use super::{
    CharProps, CmdError, CmdResult, InlineObject, NoteKind, Paragraph, PartKind, Pos, Selection, Session, StoryRef, Value, delete_selection, json, p,
    para_block,
};

pub(super) fn note(s: &mut Session, v: &Value, kind: NoteKind) -> CmdResult {
    let text = p::str(v, "text").unwrap_or("").to_string();
    // A custom mark: a few characters, as Word's dialog takes.
    let custom: String = p::str(v, "mark").unwrap_or("").trim().chars().filter(|c| !c.is_control()).take(10).collect();
    let stream = if kind == NoteKind::Footnote {
        match v.get("stream") {
            None => 0,
            Some(value) => {
                let raw = value.as_u64().ok_or_else(|| CmdError::Params("`stream` must be 0-255".into()))?;
                u8::try_from(raw).map_err(|_| CmdError::Params("`stream` must be 0-255".into()))?
            }
        }
    } else {
        if v.get("stream").is_some() {
            return Err(CmdError::Params("`stream` applies only to footnotes".into()));
        }
        0
    };
    if stream != 0 && !s.doc.note_streams.contains_key(&stream) {
        return Err(CmdError::Params(format!("footnote layer {stream} is not defined")));
    }
    let (pk, style, refstyle) = match kind {
        NoteKind::Footnote => (PartKind::Footnote, "FootnoteText", "FootnoteReference"),
        NoteKind::Endnote => (PartKind::Endnote, "EndnoteText", "EndnoteReference"),
    };
    let mut para = Paragraph::new().styled(style);
    let id = s.doc.try_add_part(pk, Vec::new())?;
    if stream != 0 {
        let part = s.doc.parts.get_mut(&id).ok_or_else(|| CmdError::Params("could not find the new footnote part".into()))?;
        part.stream = stream;
    }
    para.insert_object(
        0,
        InlineObject::NoteRef { kind, id, custom: custom.clone() },
        &CharProps { style: Some(refstyle.into()), ..Default::default() },
    )?;
    let len = para.len();
    para.insert_text(len, &format!(" {text}"), &CharProps::default())?;
    s.doc.set_story(StoryRef::Part(id), vec![para_block(para)])?;
    let dbg = std::env::var_os("ASTROWORLD_DEBUG_NOTES").is_some();
    if dbg {
        eprintln!("NOTE caret before: {:?}", s.sel.focus);
    }
    let at = delete_selection(s)?;
    if dbg {
        eprintln!("NOTE at: {at:?}");
    }
    s.doc.insert_object(&at, InlineObject::NoteRef { kind, id, custom }, &CharProps { style: Some(refstyle.into()), ..Default::default() })?;
    // Like Word, the caret moves into the new note.
    s.sel = Selection::caret(s.doc.end_of(StoryRef::Part(id)));
    Ok(json!({"id": id}))
}

fn note_separator_mode(blocks: Option<&wordcraft_doc::Blocks>) -> &'static str {
    let Some(blocks) = blocks else { return "inherit" };
    if blocks.is_empty() {
        return "none";
    }
    if blocks.len() == 1
        && let Some(para) = blocks[0].as_para()
        && para.objects.len() == 1
        && para.plain_text().is_empty()
        && let Some(continuation) = para.objects.first().and_then(InlineObject::as_note_separator)
    {
        return if continuation { "longLine" } else { "shortLine" };
    }
    "custom"
}

/// A separator mode replaces only that separator; unset or `inherit` follows ordinary footnotes.
fn note_separator_blocks(value: Option<&Value>, key: &str) -> Result<Option<Option<wordcraft_doc::Blocks>>, CmdError> {
    let Some(value) = value else { return Ok(None) };
    let mode = match value {
        Value::Null => "inherit",
        Value::String(mode) => mode.as_str(),
        _ => return Err(CmdError::Params(format!("`{key}` must be inherit, shortLine, longLine, none, or null"))),
    };
    let blocks = match mode {
        "inherit" => None,
        "none" => Some(Vec::new()),
        "shortLine" | "longLine" => {
            let mut para = Paragraph::new();
            para.insert_object(0, InlineObject::note_separator(mode == "longLine"), &CharProps::default())?;
            Some(vec![para_block(para)])
        }
        _ => return Err(CmdError::Params(format!("unknown `{key}` mode {mode:?}; use inherit, shortLine, longLine, or none"))),
    };
    Ok(Some(blocks))
}

/// `references.noteStream`: put a note in a footnote stream (a layer of apparatus), defining the
/// stream the first time it is used. Stream 0 is the ordinary footnotes.
pub(in crate::cmd) fn note_stream(s: &mut Session, v: &Value) -> CmdResult {
    let num = |k: &str| v.get(k).and_then(Value::as_u64);
    // No `stream`: the streams this document defines, for the dialog that edits them. The heading
    // is reported as it prints (unset means on when the stream has a name).
    let Some(stream) = num("stream").and_then(|n| u8::try_from(n).ok()) else {
        if v.get("stream").is_some() {
            return Err(CmdError::Params("`stream` must be 0-255 (0 = the ordinary footnotes)".into()));
        }
        let streams: Vec<Value> = s
            .doc
            .note_streams
            .iter()
            .map(|(id, d)| {
                json!({
                    "stream": id,
                    "name": d.name,
                    "order": d.order,
                    "inline": d.inline,
                    "heading": d.heading.unwrap_or(!d.name.is_empty()),
                    "numFmt": d.props.num_fmt.map_or("default", |f| f.ooxml()),
                    "numStart": d.props.num_start.unwrap_or(1),
                    "numRestart": d.props.num_restart.unwrap_or_default().ooxml(),
                    "numStartOverride": d.props.num_start,
                    "numRestartOverride": d.props.num_restart.map(|restart| restart.ooxml()),
                    "separator": note_separator_mode(d.separators.separator.as_ref()),
                    "continuationSeparator": note_separator_mode(d.separators.continuation_separator.as_ref()),
                })
            })
            .collect();
        return Ok(json!({"streams": streams}));
    };
    if p::bool(v, "remove") == Some(true) {
        if stream == 0 {
            return Err(CmdError::Params("the ordinary footnote stream can't be removed".into()));
        }
        let removed = s.doc.note_streams.remove(&stream).is_some();
        let marker_style = format!("AstrowordNote{stream}");
        let mut moved_notes = 0usize;
        for part in s.doc.parts.values_mut().filter(|part| part.kind == PartKind::Footnote && part.stream == stream) {
            part.stream = 0;
            if let Some(block) = part.blocks.first_mut()
                && let wordcraft_doc::Block::Para(para) = std::sync::Arc::make_mut(block)
                && para.props.style.as_deref() == Some(marker_style.as_str())
            {
                para.props.style = Some("FootnoteText".into());
                para.touch();
            }
            moved_notes += 1;
        }
        return Ok(json!({"stream": stream, "removed": removed, "movedNotes": moved_notes}));
    }
    // Omitted `id` moves the note holding the caret; explicit null only defines or edits the
    // stream. The dialog uses null because it resubmits all layer definitions even from a note.
    let id = match v.get("id") {
        Some(Value::Null) => None,
        Some(value) => {
            let id = value.as_u64().ok_or_else(|| CmdError::Params("`id` must be a note part id or null".into()))?;
            Some(u32::try_from(id).map_err(|_| CmdError::Params("`id` is out of range".into()))?)
        }
        None => match s.sel.focus.story {
            StoryRef::Part(id) => Some(id),
            _ => None,
        },
    };
    if let Some(id) = id
        && !s.doc.parts.get(&id).is_some_and(|p| p.kind == PartKind::Footnote)
    {
        return Err(CmdError::Params(format!("{id} is not a footnote")));
    }
    if id.is_none() && stream == 0 {
        return Err(CmdError::Params("put the caret in the note, or give `id`".into()));
    }
    if stream > 0 {
        use wordcraft_doc::section::{MAX_NOTE_START, NoteRestart, NumFormat};
        let num_fmt = match v.get("numFmt") {
            None => None,
            Some(Value::Null) => Some(None),
            Some(Value::String(s)) if s == "default" => Some(None),
            Some(Value::String(f)) if NumFormat::from_ooxml(f).ooxml() == f => Some(Some(NumFormat::from_ooxml(f))),
            Some(Value::String(f)) => return Err(CmdError::Params(format!("unknown number format {f:?}"))),
            Some(_) => return Err(CmdError::Params("`numFmt` must be a number format or `default`".into())),
        };
        let num_start = match v.get("numStart") {
            None => None,
            Some(Value::Null) => Some(None),
            Some(value) => {
                let n = value.as_f64().ok_or_else(|| CmdError::Params("`numStart` must be a number".into()))?;
                Some(Some(n.round().clamp(1.0, f64::from(MAX_NOTE_START)) as u32))
            }
        };
        let num_restart = match v.get("numRestart") {
            None => None,
            Some(Value::Null) => Some(None),
            Some(Value::String(r)) => Some(Some(
                NoteRestart::from_ooxml(r)
                    .ok_or_else(|| CmdError::Params(format!("unknown `numRestart` {r:?}; use continuous, eachSect or eachPage")))?,
            )),
            Some(_) => return Err(CmdError::Params("`numRestart` must be continuous, eachSect, eachPage, or null".into())),
        };
        let separator = note_separator_blocks(v.get("separator"), "separator")?;
        let continuation_separator = note_separator_blocks(v.get("continuationSeparator"), "continuationSeparator")?;
        let order = v.get("order").and_then(Value::as_i64).and_then(|n| i32::try_from(n).ok()).unwrap_or(i32::from(stream));
        let def = s.doc.note_streams.entry(stream).or_default();
        if let Some(name) = p::str(v, "name") {
            def.name = name.to_string();
        }
        def.order = order;
        if let Some(inline) = p::bool(v, "inline") {
            def.inline = inline;
        }
        if let Some(heading) = p::bool(v, "heading") {
            def.heading = Some(heading);
        }
        if let Some(value) = num_fmt {
            def.props.num_fmt = value;
        }
        if let Some(value) = num_start {
            def.props.num_start = value;
        }
        if let Some(value) = num_restart {
            def.props.num_restart = value;
        }
        if let Some(value) = separator {
            def.separators.separator = value;
        }
        if let Some(value) = continuation_separator {
            def.separators.continuation_separator = value;
        }
    }
    if let Some(id) = id
        && let Some(part) = s.doc.parts.get_mut(&id)
    {
        part.stream = stream;
    }
    Ok(json!({"id": id, "stream": stream}))
}

/// `references.noteOptions`: footnote or endnote placement, number format, start and restart,
/// for the whole document (each section then follows it) or the selection's sections.
pub(crate) fn note_options(s: &mut Session, v: &Value) -> CmdResult {
    use wordcraft_doc::section::{MAX_NOTE_START, NotePos, NoteProps, NoteRestart, NumFormat};
    let fmt = |k: &str| -> Result<Option<NumFormat>, CmdError> {
        match p::str(v, k) {
            None => Ok(None),
            Some(f) if NumFormat::from_ooxml(f).ooxml() == f => Ok(Some(NumFormat::from_ooxml(f))),
            Some(f) => Err(CmdError::Params(format!("unknown number format {f:?}"))),
        }
    };
    // The earlier form: the document's number formats.
    let (old_foot, old_end) = (fmt("footnoteFormat")?, fmt("endnoteFormat")?);
    let endnote = match p::str(v, "kind") {
        None | Some("footnote") => false,
        Some("endnote") => true,
        Some(k) => return Err(CmdError::Params(format!("unknown `kind` {k:?}; use footnote or endnote"))),
    };
    let pos = match p::str(v, "pos") {
        None => None,
        Some(x) => match NotePos::from_ooxml(x) {
            Some(p @ (NotePos::PageBottom | NotePos::BeneathText)) if !endnote => Some(p),
            Some(p @ (NotePos::SectEnd | NotePos::DocEnd)) if endnote => Some(p),
            _ => {
                let ok = if endnote { "sectEnd or docEnd" } else { "pageBottom or beneathText" };
                return Err(CmdError::Params(format!("`pos` {x:?} doesn't apply here; use {ok}")));
            }
        },
    };
    let num_restart = match p::str(v, "numRestart") {
        None => None,
        Some(r) => match NoteRestart::from_ooxml(r) {
            Some(NoteRestart::EachPage) if endnote => return Err(CmdError::Params("endnotes can't start again on each page".into())),
            Some(r) => Some(r),
            None => return Err(CmdError::Params(format!("unknown `numRestart` {r:?}; use continuous, eachSect or eachPage"))),
        },
    };
    let change = NoteProps {
        pos,
        num_fmt: fmt("numFmt")?,
        num_start: p::f32(v, "numStart").map(|n| n.round().clamp(1.0, MAX_NOTE_START as f32) as u32),
        num_restart,
    };
    let whole = match p::str(v, "scope") {
        None | Some("document") => true,
        Some("section") => false,
        Some(x) => return Err(CmdError::Params(format!("unknown `scope` {x:?}; use document or section"))),
    };
    // Set `from`'s fields on `to`; `clear` instead unsets the fields `from` sets.
    let merge = |to: &mut NoteProps, from: &NoteProps, clear: bool| {
        if from.pos.is_some() {
            to.pos = if clear { None } else { from.pos };
        }
        if from.num_fmt.is_some() {
            to.num_fmt = if clear { None } else { from.num_fmt };
        }
        if from.num_start.is_some() {
            to.num_start = if clear { None } else { from.num_start };
        }
        if from.num_restart.is_some() {
            to.num_restart = if clear { None } else { from.num_restart };
        }
    };
    fn pick(sect: &mut wordcraft_doc::SectionProps, endnote: bool) -> &mut NoteProps {
        if endnote { &mut sect.endnote_pr } else { &mut sect.footnote_pr }
    }
    if change.is_empty() {
        // Nothing to change: the options in effect.
    } else if whole {
        let st = &mut s.doc.settings;
        if let Some(f) = change.num_fmt {
            *(if endnote { &mut st.endnote_format } else { &mut st.footnote_format }) = f;
        }
        merge(if endnote { &mut st.endnote_pr } else { &mut st.footnote_pr }, &NoteProps { num_fmt: None, ..change }, false);
        // Every section follows the document now.
        let ends: Vec<usize> = s.doc.sections().iter().map(|(e, _)| *e).collect();
        for e in ends {
            merge(pick(s.doc.section_mut(e), endnote), &change, true);
        }
    } else {
        crate::cmd::page::with_sect(s, |sect| merge(pick(sect, endnote), &change, false))?;
    }
    if let Some(f) = old_foot {
        s.doc.settings.footnote_format = f;
    }
    if let Some(f) = old_end {
        s.doc.settings.endnote_format = f;
    }
    let sect = crate::cmd::page::sect(s);
    Ok(json!({
        "footnote": s.doc.note_options(&sect, false),
        "endnote": s.doc.note_options(&sect, true),
        "footnoteFormat": s.doc.settings.footnote_format,
        "endnoteFormat": s.doc.settings.endnote_format,
    }))
}

pub(super) fn note_refs(s: &Session, kind: Option<NoteKind>) -> Vec<Pos> {
    let mut v = Vec::new();
    for path in s.doc.para_paths(StoryRef::Body) {
        let Some(p) = s.doc.para(StoryRef::Body, &path) else { continue };
        for o in p.object_offsets() {
            if let Some(InlineObject::NoteRef { kind: k, .. }) = p.object_at(o)
                && (kind.is_none() || kind == Some(*k))
            {
                v.push(Pos { story: StoryRef::Body, path: path.clone(), off: o });
            }
        }
    }
    v
}
