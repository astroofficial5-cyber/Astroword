//! Bounded conversion between craft-wordmodel and Astroword's document model.

use std::collections::HashMap;
use std::sync::Arc;

use craft_docx::DocxError;
use serde::Serialize;
use serde::de::DeserializeOwned;

pub(crate) fn convert<T, U>(value: T) -> Result<U, DocxError>
where
    T: Serialize,
    U: DeserializeOwned,
{
    let bytes = serde_json::to_vec(&value).map_err(|error| DocxError::Xml(format!("shared model conversion: {error}")))?;
    drop(value);
    serde_json::from_slice(&bytes).map_err(|error| DocxError::Xml(format!("shared model conversion: {error}")))
}

pub(crate) fn convert_ref<T, U>(value: &T) -> Result<U, DocxError>
where
    T: Serialize + ?Sized,
    U: DeserializeOwned,
{
    let bytes = serde_json::to_vec(value).map_err(|error| DocxError::Xml(format!("shared model conversion: {error}")))?;
    serde_json::from_slice(&bytes).map_err(|error| DocxError::Xml(format!("shared model conversion: {error}")))
}

// ---------------------------------------------------------------------------
// From Shared Model -> Astroword Document
// ---------------------------------------------------------------------------

type GraphicCache = HashMap<usize, Arc<wordcraft_doc::graphic::Graphic>>;

fn blocks_from_shared(source: craft_wordmodel::Blocks, graphics: &mut GraphicCache) -> Result<wordcraft_doc::Blocks, DocxError> {
    source
        .into_iter()
        .map(|block| {
            let block = Arc::try_unwrap(block).unwrap_or_else(|shared| (*shared).clone());
            block_value_from_shared(block, graphics).map(Arc::new)
        })
        .collect()
}

fn block_value_from_shared(source: craft_wordmodel::Block, graphics: &mut GraphicCache) -> Result<wordcraft_doc::Block, DocxError> {
    match source {
        craft_wordmodel::Block::Para(paragraph) => paragraph_value_from_shared(paragraph, graphics).map(wordcraft_doc::Block::Para),
        craft_wordmodel::Block::Table(table) => table_value_from_shared(table, graphics).map(wordcraft_doc::Block::Table),
    }
}

fn paragraph_value_from_shared(
    source: craft_wordmodel::para::Paragraph,
    graphics: &mut GraphicCache,
) -> Result<wordcraft_doc::para::Paragraph, DocxError> {
    let craft_wordmodel::para::Paragraph { text, runs, props, mark, objects, section, .. } = source;
    let mut paragraph = wordcraft_doc::para::Paragraph::new();
    paragraph.text = text;
    paragraph.runs =
        runs.into_iter().map(|run| Ok(wordcraft_doc::para::Run { len: run.len, props: convert(run.props)? })).collect::<Result<_, DocxError>>()?;
    paragraph.props = convert(props)?;
    paragraph.mark = convert(mark)?;
    paragraph.objects = objects.into_iter().map(|o| object_value_from_shared(o, graphics)).collect::<Result<_, _>>()?;
    paragraph.section = section.map(|section| convert(*section).map(Box::new)).transpose()?;
    Ok(paragraph)
}

fn object_value_from_shared(
    source: craft_wordmodel::para::InlineObject,
    graphics: &mut GraphicCache,
) -> Result<wordcraft_doc::para::InlineObject, DocxError> {
    use craft_wordmodel::para::InlineObject as Source;
    use wordcraft_doc::para::InlineObject as Target;

    match source {
        Source::Image { media, w, h, alt, float, crop, fx, ole } => Ok(Target::Image {
            media,
            w,
            h,
            alt,
            float: convert(float)?,
            crop,
            fx: convert(fx)?,
            ole: ole.map(|o| convert(Arc::try_unwrap(o).unwrap_or_else(|s| (*s).clone())).map(Arc::new)).transpose()?,
        }),
        Source::Graphic { w, h, alt, float, graphic } => {
            let key = Arc::as_ptr(&graphic) as usize;
            let graphic = if let Some(cached) = graphics.get(&key) {
                Arc::clone(cached)
            } else {
                let converted: Arc<wordcraft_doc::graphic::Graphic> = Arc::new(convert(Arc::try_unwrap(graphic).unwrap_or_else(|s| (*s).clone()))?);
                graphics.insert(key, Arc::clone(&converted));
                converted
            };
            Ok(Target::Graphic { w, h, alt, float: convert(float)?, graphic })
        }
        Source::Group { w, h, float, ch_w, ch_h, children, canvas } => Ok(Target::Group {
            w,
            h,
            float: convert(float)?,
            ch_w,
            ch_h,
            children: group_children_from_shared(children, graphics)?,
            canvas: canvas.map(convert).transpose()?,
        }),
        other => convert(other),
    }
}

/// A group's members. The shared reader keeps a hyperlinked nested group whole; Astroword's
/// text box, layout and edit code looks one level deep, so lift its members into this group
/// (their offsets composed, scaled from the nested group's child space), as the reader does for
/// an unlinked one. The nested group's own link is dropped.
// lean: nested groups are flattened until Astroword supports them (follow-up issue).
fn group_children_from_shared(
    children: Vec<craft_wordmodel::para::GroupChild>,
    graphics: &mut GraphicCache,
) -> Result<Vec<wordcraft_doc::para::GroupChild>, DocxError> {
    let mut out = Vec::with_capacity(children.len());
    for c in children {
        let (x, y) = (c.x, c.y);
        match object_value_from_shared(c.obj, graphics)? {
            wordcraft_doc::para::InlineObject::Group { w, h, ch_w, ch_h, children, .. } => {
                let (kx, ky) = (if ch_w > 0.0 { w / ch_w } else { 1.0 }, if ch_h > 0.0 { h / ch_h } else { 1.0 });
                // `children` is already flat: the recursion converted the nested group first.
                out.extend(children.into_iter().map(|m| wordcraft_doc::para::GroupChild { x: x + m.x * kx, y: y + m.y * ky, obj: m.obj }));
            }
            obj => out.push(wordcraft_doc::para::GroupChild { x, y, obj }),
        }
    }
    Ok(out)
}

fn table_value_from_shared(source: craft_wordmodel::table::Table, graphics: &mut GraphicCache) -> Result<wordcraft_doc::table::Table, DocxError> {
    Ok(wordcraft_doc::table::Table {
        props: convert(source.props)?,
        grid: source.grid,
        rows: source.rows.into_iter().map(|r| row_value_from_shared(r, graphics)).collect::<Result<_, _>>()?,
        controls: convert(source.controls)?,
    })
}

fn row_value_from_shared(source: craft_wordmodel::table::Row, graphics: &mut GraphicCache) -> Result<wordcraft_doc::table::Row, DocxError> {
    Ok(wordcraft_doc::table::Row {
        props: convert(source.props)?,
        cells: source.cells.into_iter().map(|c| cell_value_from_shared(c, graphics)).collect::<Result<_, _>>()?,
        controls: convert(source.controls)?,
    })
}

fn cell_value_from_shared(source: craft_wordmodel::table::Cell, graphics: &mut GraphicCache) -> Result<wordcraft_doc::table::Cell, DocxError> {
    Ok(wordcraft_doc::table::Cell {
        props: convert(source.props)?,
        blocks: blocks_from_shared(source.blocks, graphics)?,
        controls: convert(source.controls)?,
    })
}

fn part_value_from_shared(source: craft_wordmodel::Part, graphics: &mut GraphicCache) -> Result<wordcraft_doc::Part, DocxError> {
    Ok(wordcraft_doc::Part {
        kind: convert(source.kind)?,
        blocks: blocks_from_shared(source.blocks, graphics)?,
        body: convert(source.body)?,
        stream: 0,
    })
}

fn glossary_value_from_shared(
    source: craft_wordmodel::BuildingBlock,
    graphics: &mut GraphicCache,
) -> Result<wordcraft_doc::BuildingBlock, DocxError> {
    Ok(wordcraft_doc::BuildingBlock {
        name: source.name,
        gallery: source.gallery,
        category: source.category,
        description: source.description,
        guid: source.guid,
        style: source.style,
        types: source.types,
        behaviors: source.behaviors,
        blocks: blocks_from_shared(source.blocks, graphics)?,
    })
}

fn note_separators_from_shared(
    source: craft_wordmodel::NoteSeparators,
    graphics: &mut GraphicCache,
) -> Result<wordcraft_doc::NoteSeparators, DocxError> {
    let craft_wordmodel::NoteSeparators { separator, continuation_separator, continuation_notice } = source;
    let mut blocks = |b: Option<craft_wordmodel::Blocks>| b.map(|b| blocks_from_shared(b, graphics)).transpose();
    Ok(wordcraft_doc::NoteSeparators {
        separator: blocks(separator)?,
        continuation_separator: blocks(continuation_separator)?,
        continuation_notice: blocks(continuation_notice)?,
    })
}

fn missing_pictures_from_shared(source: craft_wordmodel::MissingPictures) -> Result<wordcraft_doc::MissingPictures, DocxError> {
    let mut target = wordcraft_doc::MissingPictures::default();
    target.truncated = source.truncated;
    target.total = source.total;
    target.main = source.main;
    target.part_names = source.part_names;
    target.media_parts = source.media_parts;
    for item in source.list {
        target.list.push(convert(item)?);
    }
    Ok(target)
}

/// Converts the shared reader's model without copying the full document or its embedded media.
pub fn from_shared_model(mut source: craft_wordmodel::Document) -> Result<wordcraft_doc::Document, DocxError> {
    let mut fit_state = None;
    let fit_key = source.passthrough.keys().find(|k| k.eq_ignore_ascii_case(crate::fit::PART)).cloned();
    if let Some(key) = fit_key
        && let Some(xml_bytes) = source.passthrough.get(&key)
        && let Some(state) = crate::fit::read_from_bytes(xml_bytes)
    {
        fit_state = Some(state);
        source.passthrough.remove(&key);
    }

    // The index registry is our own custom XML part too; Word has no equivalent store for it.
    let mut indexes = wordcraft_doc::indexes::Indexes::default();
    let index_key = source.passthrough.keys().find(|k| k.eq_ignore_ascii_case(crate::indexes::PART)).cloned();
    if let Some(key) = index_key
        && let Some(xml_bytes) = source.passthrough.get(&key)
        && let Some(registry) = crate::indexes::read_from_bytes(xml_bytes)
    {
        indexes = registry;
        source.passthrough.remove(&key);
    }

    // The private part is primary; a standard settings docVar backs it up when an editor drops
    // custom XML. The style on a note's first paragraph also identifies its stream.
    let mut note_streams = std::collections::BTreeMap::new();
    let streams_key = source.passthrough.keys().find(|k| k.eq_ignore_ascii_case(crate::streams::PART)).cloned();
    if let Some(key) = streams_key
        && let Some(xml_bytes) = source.passthrough.get(&key)
        && let Some(defs) = crate::streams::read_from_bytes(xml_bytes)
    {
        note_streams = defs;
        source.passthrough.remove(&key);
    }
    let settings_streams = source.passthrough.get("wordcraft:settings.orig").and_then(|xml_bytes| crate::streams::read_from_settings(xml_bytes));
    if note_streams.is_empty()
        && let Some(defs) = settings_streams
    {
        note_streams = defs;
    }

    let craft_wordmodel::Document {
        body,
        last_section,
        parts,
        styles,
        numbering,
        comments,
        revisions,
        settings,
        core,
        sources,
        custom_props,
        footnote_separators,
        endnote_separators,
        media,
        passthrough,
        glossary,
        missing_pictures,
        ..
    } = source;

    let mut graphics = GraphicCache::new();
    let mut document = wordcraft_doc::Document::new();
    document.body = blocks_from_shared(body, &mut graphics)?;
    document.last_section = convert(last_section)?;
    document.parts = parts.into_iter().map(|(id, part)| Ok((id, part_value_from_shared(part, &mut graphics)?))).collect::<Result<_, DocxError>>()?;
    document.styles = Arc::new(convert((*styles).clone())?);
    document.numbering = Arc::new(convert((*numbering).clone())?);
    document.comments = convert(comments)?;
    document.revisions = convert(revisions)?;
    // The shared model keeps an omitted `compatibilityMode` as `None` (Word 2007 rules); the app model has no `None`.
    let compat_mode = settings.effective_compat_mode();
    document.settings = convert(settings)?;
    document.settings.compat_mode = compat_mode;
    document.core = convert(core)?;
    document.sources = convert(sources)?;
    document.custom_props = convert(custom_props)?;
    document.footnote_separators = note_separators_from_shared(footnote_separators, &mut graphics)?;
    document.endnote_separators = note_separators_from_shared(endnote_separators, &mut graphics)?;
    document.media = media;
    document.passthrough = passthrough;
    document.glossary = glossary.into_iter().map(|g| glossary_value_from_shared(g, &mut graphics)).collect::<Result<_, _>>()?;
    document.missing_pictures = missing_pictures_from_shared(missing_pictures)?;
    document.fit_state = fit_state;
    document.indexes = indexes;
    // Each footnote's stream comes from the style of its first paragraph. If neither the private
    // part nor settings backup defines a stream, it is rebuilt with default numbering. If
    // LibreOffice renames our style id, the settings docVar lets us recover it only from a unique
    // custom style with the saved layer name and FootnoteText base; an ordinary custom footnote
    // style is not guessed to be a separate stream.
    let sheet = &document.styles;
    for part in document.parts.values_mut() {
        if part.kind != wordcraft_doc::PartKind::Footnote {
            continue;
        }
        let Some(style) = part.blocks.first().and_then(|b| b.as_para()).and_then(|p| p.props.style.as_deref()) else { continue };
        let style_info = sheet.styles.iter().find(|candidate| candidate.id == style);
        let Some(k) = crate::streams::stream_of_style(style).or_else(|| {
            style_info.and_then(|candidate| {
                crate::streams::stream_of_renamed_style(
                    style,
                    &candidate.name,
                    candidate.based_on.as_deref(),
                    candidate.kind == wordcraft_doc::StyleKind::Paragraph,
                    candidate.builtin,
                    &note_streams,
                )
            })
        }) else {
            continue;
        };
        part.stream = k;
        // The style's own name is the layer's name, so a stream the private part does not define
        // keeps its name too, as long as the style survived (Word keeps styles it can see).
        note_streams.entry(k).or_insert_with(|| {
            let name = style_info.map(|s| s.name.clone()).unwrap_or_else(|| format!("layer {k}"));
            wordcraft_doc::NoteStream { name, order: i32::from(k), ..Default::default() }
        });
    }
    document.note_streams = note_streams;
    Ok(document)
}

// ---------------------------------------------------------------------------
// To Shared Model (from Astroword Document)
// ---------------------------------------------------------------------------

fn blocks_to_shared(source: &wordcraft_doc::Blocks) -> Result<craft_wordmodel::Blocks, DocxError> {
    source.iter().map(|block| block_value_to_shared(block).map(Arc::new)).collect()
}

fn block_value_to_shared(source: &wordcraft_doc::Block) -> Result<craft_wordmodel::Block, DocxError> {
    match source {
        wordcraft_doc::Block::Para(paragraph) => paragraph_value_to_shared(paragraph).map(craft_wordmodel::Block::Para),
        wordcraft_doc::Block::Table(table) => table_value_to_shared(table).map(craft_wordmodel::Block::Table),
    }
}

fn finite(v: f32) -> f32 {
    if v.is_finite() { v } else { 0.0 }
}

fn sanitize_para_props(mut props: wordcraft_doc::ParaProps) -> wordcraft_doc::ParaProps {
    if let Some(ls) = &mut props.line_spacing {
        match ls {
            wordcraft_doc::props::LineSpacing::Multiple(v) => *v = finite(*v),
            wordcraft_doc::props::LineSpacing::Exactly(v) => *v = finite(*v),
            wordcraft_doc::props::LineSpacing::AtLeast(v) => *v = finite(*v),
        }
    }
    for field in [&mut props.indent_left, &mut props.indent_right, &mut props.indent_first, &mut props.space_before, &mut props.space_after] {
        if let Some(v) = field
            && !v.is_finite()
        {
            *v = 0.0;
        }
    }
    props
}

fn sanitize_char_props(mut props: wordcraft_doc::CharProps) -> wordcraft_doc::CharProps {
    for field in [&mut props.size, &mut props.spacing] {
        if let Some(v) = field
            && !v.is_finite()
        {
            *v = 0.0;
        }
    }
    props
}

fn paragraph_value_to_shared(source: &wordcraft_doc::para::Paragraph) -> Result<craft_wordmodel::para::Paragraph, DocxError> {
    let mut paragraph = craft_wordmodel::para::Paragraph::new();
    paragraph.text = source.text.clone();
    paragraph.runs = source
        .runs
        .iter()
        .map(|run| Ok(craft_wordmodel::para::Run { len: run.len, props: convert(sanitize_char_props(run.props.clone()))? }))
        .collect::<Result<_, DocxError>>()?;
    paragraph.props = convert(sanitize_para_props(source.props.clone()))?;
    paragraph.mark = convert(sanitize_char_props(source.mark.clone()))?;
    paragraph.objects = source.objects.iter().map(object_value_to_shared).collect::<Result<_, _>>()?;
    paragraph.section = source.section.as_ref().map(|section| convert_ref(section.as_ref()).map(Box::new)).transpose()?;
    Ok(paragraph)
}

fn object_value_to_shared(source: &wordcraft_doc::para::InlineObject) -> Result<craft_wordmodel::para::InlineObject, DocxError> {
    use craft_wordmodel::para::InlineObject as Target;
    use wordcraft_doc::para::InlineObject as Source;

    match source {
        Source::Image { media, w, h, alt, float, crop, fx, ole } => Ok(Target::Image {
            media: media.clone(),
            w: finite(*w),
            h: finite(*h),
            alt: alt.clone(),
            float: convert_ref(float)?,
            crop: [finite(crop[0]), finite(crop[1]), finite(crop[2]), finite(crop[3])],
            fx: convert_ref(fx)?,
            ole: ole.as_ref().map(|o| convert_ref(o.as_ref()).map(Arc::new)).transpose()?,
        }),
        Source::Group { w, h, float, ch_w, ch_h, children, canvas } => Ok(Target::Group {
            w: *w,
            h: *h,
            float: convert_ref(float)?,
            ch_w: *ch_w,
            ch_h: *ch_h,
            children: children.iter().map(group_child_value_to_shared).collect::<Result<_, _>>()?,
            canvas: canvas.as_ref().map(convert_ref).transpose()?,
        }),
        other => convert_ref(other),
    }
}

fn group_child_value_to_shared(source: &wordcraft_doc::para::GroupChild) -> Result<craft_wordmodel::para::GroupChild, DocxError> {
    Ok(craft_wordmodel::para::GroupChild { link: None, x: source.x, y: source.y, obj: object_value_to_shared(&source.obj)? })
}

fn table_value_to_shared(source: &wordcraft_doc::table::Table) -> Result<craft_wordmodel::table::Table, DocxError> {
    Ok(craft_wordmodel::table::Table {
        props: convert_ref(&source.props)?,
        grid: source.grid.clone(),
        rows: source.rows.iter().map(row_value_to_shared).collect::<Result<_, _>>()?,
        controls: convert_ref(&source.controls)?,
    })
}

fn row_value_to_shared(source: &wordcraft_doc::table::Row) -> Result<craft_wordmodel::table::Row, DocxError> {
    Ok(craft_wordmodel::table::Row {
        props: convert_ref(&source.props)?,
        cells: source.cells.iter().map(cell_value_to_shared).collect::<Result<_, _>>()?,
        controls: convert_ref(&source.controls)?,
    })
}

fn cell_value_to_shared(source: &wordcraft_doc::table::Cell) -> Result<craft_wordmodel::table::Cell, DocxError> {
    Ok(craft_wordmodel::table::Cell {
        props: convert_ref(&source.props)?,
        blocks: blocks_to_shared(&source.blocks)?,
        controls: convert_ref(&source.controls)?,
    })
}

fn part_value_to_shared(source: &wordcraft_doc::Part) -> Result<craft_wordmodel::Part, DocxError> {
    Ok(craft_wordmodel::Part { kind: convert_ref(&source.kind)?, blocks: blocks_to_shared(&source.blocks)?, body: convert_ref(&source.body)? })
}

fn glossary_value_to_shared(source: &wordcraft_doc::BuildingBlock) -> Result<craft_wordmodel::BuildingBlock, DocxError> {
    Ok(craft_wordmodel::BuildingBlock {
        name: source.name.clone(),
        gallery: source.gallery.clone(),
        category: source.category.clone(),
        description: source.description.clone(),
        guid: source.guid.clone(),
        style: source.style.clone(),
        types: source.types.clone(),
        behaviors: source.behaviors.clone(),
        blocks: blocks_to_shared(&source.blocks)?,
    })
}

fn missing_pictures_to_shared(source: &wordcraft_doc::MissingPictures) -> Result<craft_wordmodel::MissingPictures, DocxError> {
    let mut target = craft_wordmodel::MissingPictures::default();
    target.truncated = source.truncated;
    target.total = source.total;
    target.main = source.main.clone();
    target.part_names = source.part_names.clone();
    target.media_parts = source.media_parts.clone();
    for item in &source.list {
        target.list.push(convert_ref(item)?);
    }
    Ok(target)
}

/// Register `part` as a custom XML store: its bytes in `passthrough`, plus the manifest and root
/// entries that make the package declare it. Word keeps custom XML stores as ordinary parts, and
/// ours are namespaced so they can never be mistaken for a user's data.
fn add_custom_part(document: &mut craft_wordmodel::Document, part: &str, xml: Vec<u8>) {
    document.passthrough.insert(part.into(), Arc::new(xml));
    const CUSTOM_XML_ROOTS: &str = "wordcraft:customXml.roots";
    const EMBEDDED_PARTS: &str = "wordcraft:embedded.parts";

    let manifest_entry = format!("P\t{part}\tapplication/xml\n");
    let manifest = match document.passthrough.get_mut(EMBEDDED_PARTS) {
        Some(existing) => {
            let mut text = String::from_utf8_lossy(existing).to_string();
            if !text.contains(part) {
                text.push_str(&manifest_entry);
            }
            Arc::new(text.into_bytes())
        }
        None => Arc::new(manifest_entry.into_bytes()),
    };
    document.passthrough.insert(EMBEDDED_PARTS.into(), manifest);

    let root_entry = format!("D\thttp://schemas.openxmlformats.org/officeDocument/2006/relationships/customXml\t{part}\n");
    let roots = match document.passthrough.get_mut(CUSTOM_XML_ROOTS) {
        Some(existing) => {
            let mut text = String::from_utf8_lossy(existing).to_string();
            if !text.contains(part) {
                text.push_str(&root_entry);
            }
            Arc::new(text.into_bytes())
        }
        None => Arc::new(root_entry.into_bytes()),
    };
    document.passthrough.insert(CUSTOM_XML_ROOTS.into(), roots);
}

/// Converts a Astroword document to the shared model for serialization.
pub fn to_shared_model(source: &wordcraft_doc::Document) -> Result<craft_wordmodel::Document, DocxError> {
    // Everything this crate writes is Astroword's, including the name in docProps/app.xml.
    craft_docx::set_application_name(crate::APP_NAME);
    let mut document = craft_wordmodel::Document::new();
    document.body = blocks_to_shared(&source.body)?;
    document.last_section = convert_ref(&source.last_section)?;
    document.parts = source.parts.iter().map(|(&id, part)| Ok((id, part_value_to_shared(part)?))).collect::<Result<_, DocxError>>()?;
    document.styles = Arc::new(convert_ref(source.styles.as_ref())?);
    document.numbering = Arc::new(convert_ref(source.numbering.as_ref())?);
    document.comments = convert_ref(&source.comments)?;
    document.revisions = convert_ref(&source.revisions)?;
    document.settings = convert_ref(&source.settings)?;
    document.core = convert_ref(&source.core)?;
    document.sources = convert_ref(&source.sources)?;
    document.custom_props = convert_ref(&source.custom_props)?;
    document.footnote_separators = convert_ref(&source.footnote_separators)?;
    document.endnote_separators = convert_ref(&source.endnote_separators)?;
    document.media = source.media.clone();
    document.passthrough = source.passthrough.clone();
    crate::streams::update_settings_docvar(&mut document.passthrough, &source.note_streams)?;
    document.glossary = source.glossary.iter().map(glossary_value_to_shared).collect::<Result<_, _>>()?;
    document.missing_pictures = missing_pictures_to_shared(&source.missing_pictures)?;

    // Each stream's notes get a real style, so the reference in the note is never dangling: based
    // on Word's footnote text style, in the document's own direction, and named for the layer so a
    // typographer can restyle it in Word's gallery.
    if !source.note_streams.is_empty() {
        let mut sheet = (*document.styles).clone();
        let mut stream_style_ids = std::collections::BTreeMap::new();
        for (k, stream) in &source.note_streams {
            let id = crate::streams::style_id(*k);
            if sheet.styles.iter().any(|s| s.id == id) {
                stream_style_ids.insert(*k, id);
                continue;
            }
            let name = crate::streams::style_name(*k, stream);
            let folded_name = name.trim().to_lowercase();
            let same_named_styles: Vec<_> = sheet.styles.iter().filter(|s| s.name.trim().to_lowercase() == folded_name).collect();
            let same_named_streams = source
                .note_streams
                .iter()
                .filter(|(other_k, other)| crate::streams::style_name(**other_k, other).trim().to_lowercase() == folded_name)
                .count();
            let reusable = if same_named_styles.len() == 1 && same_named_streams == 1 {
                same_named_styles.first().filter(|style| {
                    style.kind == craft_wordmodel::StyleKind::Paragraph
                        && !style.builtin
                        && style.based_on.as_deref().is_some_and(|base| base.eq_ignore_ascii_case("FootnoteText"))
                })
            } else {
                None
            };
            if let Some(style) = reusable {
                stream_style_ids.insert(*k, style.id.clone());
                continue;
            }

            // Do not create another primary name if the source already has an ambiguous or
            // unrelated style with the layer's name. A unique gallery name keeps the stable id
            // authoritative without renaming any user style.
            let output_name = if same_named_styles.is_empty() && same_named_streams == 1 {
                name
            } else {
                let stem = format!("Astroword note {k}");
                let mut candidate = stem.clone();
                let mut suffix = 2usize;
                loop {
                    let folded_candidate = candidate.trim().to_lowercase();
                    let style_name_taken = sheet.styles.iter().any(|style| style.name.trim().to_lowercase() == folded_candidate);
                    let stream_name_taken = source
                        .note_streams
                        .iter()
                        .any(|(other_k, other)| crate::streams::style_name(*other_k, other).trim().to_lowercase() == folded_candidate);
                    if !style_name_taken && !stream_name_taken {
                        break candidate;
                    }
                    candidate = format!("{stem} ({suffix})");
                    suffix += 1;
                }
            };
            let para = craft_wordmodel::props::ParaProps { bidi: Some(source.last_section.rtl), ..Default::default() };
            sheet.styles.push(craft_wordmodel::Style {
                id: id.clone(),
                name: output_name,
                kind: craft_wordmodel::StyleKind::Paragraph,
                based_on: Some("FootnoteText".into()),
                quick: true,
                para,
                ..Default::default()
            });
            stream_style_ids.insert(*k, id);
        }
        document.styles = Arc::new(sheet);

        // LibreOffice may replace our stable style ids but keep the unique layer style. Keep
        // notes attached to that surviving style instead of adding a twin on the next save.
        for (&id, part) in &source.parts {
            let k = source.note_stream_of(id);
            if k == 0 || part.kind != wordcraft_doc::PartKind::Footnote {
                continue;
            }
            let Some(shared) = document.parts.get_mut(&id) else { continue };
            let Some(first) = shared.blocks.first_mut() else { continue };
            if let craft_wordmodel::Block::Para(p) = std::sync::Arc::make_mut(first) {
                p.props.style = Some(stream_style_ids.get(&k).cloned().unwrap_or_else(|| crate::streams::style_id(k)));
            }
        }
    }
    if !source.note_streams.is_empty() {
        let xml = crate::streams::write(&source.note_streams)?;
        add_custom_part(&mut document, crate::streams::PART, xml);
    }

    // Handle fit_state preservation through custom XML passthrough
    if let Some(fit) = &source.fit_state {
        let xml = crate::fit::write(fit)?;
        add_custom_part(&mut document, crate::fit::PART, xml);
    }
    // The index registry rides the same way: a part of our own, outside docProps/custom.xml.
    if !source.indexes.is_empty() {
        let xml = crate::indexes::write(&source.indexes)?;
        add_custom_part(&mut document, crate::indexes::PART, xml);
    }

    Ok(document)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn doc_with(objects: Vec<craft_wordmodel::para::InlineObject>) -> craft_wordmodel::Document {
        let mut source = craft_wordmodel::Document::new();
        let mut para = craft_wordmodel::para::Paragraph::new();
        para.objects = objects;
        source.body = vec![Arc::new(craft_wordmodel::Block::Para(para))];
        source
    }

    fn objects(doc: &wordcraft_doc::Document) -> Vec<wordcraft_doc::para::InlineObject> {
        doc.body.first().and_then(|b| b.as_para()).map(|p| p.objects.clone()).unwrap_or_default()
    }

    fn chart_object(spec: craft_wordmodel::chart::ChartSpec) -> craft_wordmodel::para::InlineObject {
        let graphic = craft_wordmodel::graphic::Graphic { chart: Some(Arc::new(spec)), ..Default::default() };
        craft_wordmodel::para::InlineObject::Graphic { w: 100.0, h: 60.0, alt: String::new(), float: Default::default(), graphic: Arc::new(graphic) }
    }

    fn charts(doc: &wordcraft_doc::Document) -> Vec<Option<wordcraft_doc::chart::ChartSpec>> {
        objects(doc)
            .iter()
            .filter_map(|o| match o {
                wordcraft_doc::para::InlineObject::Graphic { graphic, .. } => Some(graphic.chart.as_deref().cloned()),
                _ => None,
            })
            .collect()
    }

    /// A picture frame shape opens as a frame and keeps its own border width.
    #[test]
    fn a_frame_shape_keeps_its_kind_and_border_width() {
        let shape = |kind| craft_wordmodel::para::InlineObject::Shape {
            kind,
            w: 40.0,
            h: 30.0,
            fill: None,
            stroke: None,
            stroke_width: 1.0,
            float: Default::default(),
            story: None,
            freeform: None,
            effects: Default::default(),
            extra: craft_wordmodel::connector::ShapeExtra { corner: Some(2604), ..Default::default() },
        };
        let doc = from_shared_model(doc_with(vec![shape(craft_wordmodel::para::ShapeKind::Frame)])).expect("from_shared_model");
        let found = objects(&doc);
        let [wordcraft_doc::para::InlineObject::Shape { kind, w, extra, .. }] = found.as_slice() else { panic!("{found:?}") };
        assert_eq!((*kind, *w, extra.corner), (wordcraft_doc::para::ShapeKind::Frame, 40.0, Some(2604)));
    }

    /// A chart's series formatting and axis settings survive the trip through this model, so
    /// saving writes the chart part the reader read.
    #[test]
    fn chart_formatting_survives_the_bridge() {
        use craft_wordmodel::chart::{ChartSpec, ChartType};
        let mut formatted = ChartSpec::sample(ChartType::Line);
        formatted.series[0].fill = Some(craft_wordmodel::props::Rgb(0x12, 0x34, 0x56));
        formatted.series[0].line_w = Some(2.5);
        formatted.series[1].smooth = true;
        formatted.series[1].markers = Some(true);
        formatted.series[2].labels = Some(true);
        formatted.series[2].fmt = Some("0.0".into());
        formatted.val_axis.title = Some("Sales".into());
        formatted.val_axis.min = Some(0.0);
        formatted.cat_axis.gridlines = true;
        let mut scatter_lines = ChartSpec::sample(ChartType::Scatter);
        scatter_lines.series[0].no_line = false;
        let all = [formatted, ChartSpec::sample(ChartType::Scatter), ChartSpec::sample(ChartType::Pie), scatter_lines];
        let doc = from_shared_model(doc_with(all.iter().cloned().map(chart_object).collect())).expect("from_shared_model");
        assert!(charts(&doc).iter().all(Option::is_some));
        let back = to_shared_model(&doc).expect("to_shared_model");
        let back: Vec<ChartSpec> = back
            .body
            .first()
            .and_then(|b| b.as_para())
            .map(|p| {
                p.objects
                    .iter()
                    .filter_map(|o| match o {
                        craft_wordmodel::para::InlineObject::Graphic { graphic, .. } => graphic.chart.as_deref().cloned(),
                        _ => None,
                    })
                    .collect()
            })
            .unwrap_or_default();
        assert_eq!(back, all);
    }

    /// A scatter chart this model makes is written as markers without lines, the same part the
    /// shared model writes for its own new scatter chart.
    #[test]
    fn a_new_scatter_chart_is_written_without_lines() {
        let local = wordcraft_doc::chart::ChartSpec::sample(wordcraft_doc::chart::ChartType::Scatter);
        assert!(!local.series.is_empty() && local.series.iter().all(|s| s.no_line));
        assert_eq!(
            crate::chart_xml(&local),
            craft_docx::chart_xml(&craft_wordmodel::chart::ChartSpec::sample(craft_wordmodel::chart::ChartType::Scatter)).into_bytes()
        );
        for kind in wordcraft_doc::chart::ChartType::ALL {
            let local = wordcraft_doc::chart::ChartSpec::sample(kind);
            let shared: craft_wordmodel::chart::ChartSpec = convert_ref(&local).expect("convert");
            assert_eq!(shared, craft_wordmodel::chart::ChartSpec::sample(shared.kind), "{kind:?}");
        }
    }

    #[test]
    fn bridges_nested_stories_and_moves_media_both_directions() {
        let mut source = craft_wordmodel::Document::new();
        let long_text = "x".repeat(1 << 16);
        let mut body_para = craft_wordmodel::para::Paragraph::with_text(&long_text, Default::default());
        body_para.objects.push(craft_wordmodel::para::InlineObject::Group {
            w: 32.0,
            h: 24.0,
            float: Default::default(),
            ch_w: 64.0,
            ch_h: 48.0,
            children: vec![craft_wordmodel::para::GroupChild {
                link: None,
                x: 4.0,
                y: 6.0,
                obj: craft_wordmodel::para::InlineObject::Field {
                    instr: "PAGE".into(),
                    result: "7".into(),
                    locked: true,
                    dirty: false,
                    code: false,
                    form: String::new(),
                },
            }],
            canvas: None,
        });
        let cell = craft_wordmodel::table::Cell::with_text("nested cell");
        let table = craft_wordmodel::table::Table {
            rows: vec![craft_wordmodel::table::Row { cells: vec![cell], ..Default::default() }],
            ..Default::default()
        };
        source.body = vec![Arc::new(craft_wordmodel::Block::Para(body_para)), Arc::new(craft_wordmodel::Block::Table(table))];
        source.parts.insert(
            12,
            craft_wordmodel::Part {
                kind: craft_wordmodel::PartKind::TextBox,
                blocks: vec![craft_wordmodel::para_block(craft_wordmodel::para::Paragraph::with_text("part story", Default::default()))],
                ..Default::default()
            },
        );
        source.settings.compat_mode = Some(11);
        let image = Arc::new(vec![0x5a; 1 << 16]);
        source.media.insert("image1.png".into(), image.clone());

        let doc = from_shared_model(source).expect("from_shared_model");
        assert_eq!(doc.body.len(), 2);
        assert_eq!(doc.body[0].as_para().map(|p| p.text.as_str()), Some(long_text.as_str()));
        assert!(Arc::ptr_eq(doc.media.get("image1.png").expect("media"), &image));

        let back = to_shared_model(&doc).expect("to_shared_model");
        assert_eq!(back.body.len(), 2);
        assert_eq!(back.body[0].as_para().map(|p| p.text.as_str()), Some(long_text.as_str()));
        assert!(Arc::ptr_eq(back.media.get("image1.png").expect("media"), &image));
    }
}

#[cfg(test)]
mod note_stream_ladder_tests {
    use super::*;
    use wordcraft_doc::para::NoteKind;
    use wordcraft_doc::{InlineObject, NoteStream, PartKind, Pos};

    fn layered_document() -> (wordcraft_doc::Document, u32) {
        let mut doc = wordcraft_doc::Document::from_text("Alpha");
        let id = doc
            .add_part(PartKind::Footnote, vec![wordcraft_doc::para_block(wordcraft_doc::Paragraph::with_text("تخريج الحديث", Default::default()))]);
        if let Some(part) = doc.parts.get_mut(&id) {
            part.stream = 1;
        }
        doc.note_streams.insert(1, NoteStream { name: "تخريج الحديث".into(), order: 1, ..Default::default() });
        doc.insert_object(&Pos::body(0, 0), InlineObject::NoteRef { kind: NoteKind::Footnote, id, custom: String::new() }, &Default::default())
            .expect("insert the reference");
        (doc, id)
    }

    /// The degradation ladder, measured on the shared model Word would hand back: what survives
    /// when the private part is gone, when the style is gone, and the two together.
    #[test]
    fn note_streams_degrade_in_a_measured_order() {
        let (doc, id) = layered_document();

        // Both present: full fidelity.
        let full = from_shared_model(to_shared_model(&doc).expect("to shared")).expect("from shared");
        assert_eq!(full.note_stream_of(id), 1, "style and part: still stream 1");
        assert_eq!(full.note_streams.get(&1).map(|s| s.name.as_str()), Some("تخريج الحديث"), "style and part: the name survives");

        // The private part stripped, the style kept: membership survives, the definition is rebuilt.
        let mut no_part = to_shared_model(&doc).expect("to shared");
        no_part.passthrough.remove(crate::streams::PART);
        let rebuilt = from_shared_model(no_part).expect("from shared");
        assert_eq!(rebuilt.note_stream_of(id), 1, "part stripped: the style still names the layer");
        assert_eq!(
            rebuilt.note_streams.get(&1).map(|s| s.name.as_str()),
            Some("تخريج الحديث"),
            "part stripped: the layer and its name come back from the style"
        );
        assert_eq!(rebuilt.parts.get(&id).map(|p| p.blocks.len()), Some(1), "part stripped: the text is intact");

        // The style stripped, the private part kept: the note falls into stream 0, its text intact.
        let mut no_style = to_shared_model(&doc).expect("to shared");
        if let Some(block) = no_style.parts.get_mut(&id).and_then(|p| p.blocks.first_mut())
            && let craft_wordmodel::Block::Para(p) = std::sync::Arc::make_mut(block)
        {
            p.props.style = None;
        }
        let lost = from_shared_model(no_style).expect("from shared");
        assert_eq!(lost.note_stream_of(id), 0, "style stripped: an ordinary footnote again");
        assert_eq!(lost.parts.get(&id).map(|p| p.blocks.len()), Some(1), "style stripped: the text is intact");
    }

    #[test]
    fn a_renamed_libreoffice_style_recovers_from_the_settings_docvar() {
        let (doc, id) = layered_document();
        let mut shared = to_shared_model(&doc).expect("to shared");
        shared.passthrough.remove(crate::streams::PART);
        let custom_style =
            Arc::make_mut(&mut shared.styles).styles.iter_mut().find(|style| style.id == crate::streams::style_id(1)).expect("layer style");
        custom_style.id = "Style5".into();
        let note_para = shared
            .parts
            .get_mut(&id)
            .and_then(|part| part.blocks.first_mut())
            .and_then(|block| match Arc::make_mut(block) {
                craft_wordmodel::Block::Para(para) => Some(para),
                _ => None,
            })
            .expect("note paragraph");
        note_para.props.style = Some("Style5".into());

        let reopened = from_shared_model(shared).expect("from shared");
        assert_eq!(reopened.note_stream_of(id), 1);
        assert_eq!(reopened.note_streams.get(&1).map(|stream| stream.name.as_str()), Some("تخريج الحديث"));
        assert_eq!(reopened.parts.get(&id).map(|part| part.blocks.len()), Some(1));
    }

    #[test]
    fn renamed_libreoffice_layer_styles_are_reused_without_duplicate_names() {
        use wordcraft_doc::para::NoteKind;
        use wordcraft_doc::{InlineObject, NoteStream, PartKind, Pos};

        let mut doc = wordcraft_doc::Document::from_text("Alpha");
        let layers = [(1u8, "شرح المحقق"), (2, "تخريج الحديث"), (3, "فروق النسخ")];
        let mut notes = Vec::new();
        for (stream, name) in layers {
            let id = doc.add_part(PartKind::Footnote, vec![wordcraft_doc::para_block(wordcraft_doc::Paragraph::with_text(name, Default::default()))]);
            doc.parts.get_mut(&id).expect("note part").stream = stream;
            doc.note_streams.insert(stream, NoteStream { name: name.into(), order: i32::from(stream), ..Default::default() });
            doc.insert_object(&Pos::body(0, 0), InlineObject::NoteRef { kind: NoteKind::Footnote, id, custom: String::new() }, &Default::default())
                .expect("insert note reference");
            notes.push((stream, id, name));
        }

        // Model LibreOffice: drop our private part and replace the stable style ids with its own,
        // while retaining the unique paragraph style names and FootnoteText bases.
        let mut shared = to_shared_model(&doc).expect("to shared");
        shared.passthrough.remove(crate::streams::PART);
        for (stream, id, _) in &notes {
            let renamed_id = format!("Style{}", u16::from(*stream) + 4);
            let style =
                Arc::make_mut(&mut shared.styles).styles.iter_mut().find(|style| style.id == crate::streams::style_id(*stream)).expect("layer style");
            style.id = renamed_id.clone();
            let note_para = shared
                .parts
                .get_mut(id)
                .and_then(|part| part.blocks.first_mut())
                .and_then(|block| match Arc::make_mut(block) {
                    craft_wordmodel::Block::Para(para) => Some(para),
                    _ => None,
                })
                .expect("note paragraph");
            note_para.props.style = Some(renamed_id);
        }

        let reopened = from_shared_model(shared).expect("reopen renamed styles");
        let resaved = to_shared_model(&reopened).expect("resave without duplicate styles");
        for (stream, id, name) in &notes {
            assert_eq!(reopened.note_stream_of(*id), *stream);
            assert_eq!(reopened.note_streams.get(stream).map(|stream| stream.name.as_str()), Some(*name));
            let named_styles = resaved.styles.styles.iter().filter(|style| style.name == *name).collect::<Vec<_>>();
            assert_eq!(named_styles.len(), 1, "the layer's primary style name appears once: {name}");
            assert_eq!(named_styles[0].id, format!("Style{}", u16::from(*stream) + 4));
            let note_style = resaved
                .parts
                .get(id)
                .and_then(|part| part.blocks.first())
                .and_then(|block| block.as_para())
                .and_then(|para| para.props.style.as_deref());
            assert_eq!(note_style, Some(format!("Style{}", u16::from(*stream) + 4).as_str()));
        }

        let bytes = crate::write(&reopened).expect("write DOCX");
        let mut archive = craft_zip::Archive::open(&bytes, craft_zip::Limits { max_entries: 10_000, max_total_bytes: 64 << 20 }).expect("open DOCX");
        let xml = String::from_utf8(archive.read("word/styles.xml", 16 << 20).expect("read styles").expect("styles part")).expect("styles UTF-8");
        for (_, _, name) in &notes {
            assert_eq!(xml.matches(&format!("<w:name w:val=\"{name}\"")).count(), 1, "serialized style name is unique: {name}");
        }
        let round_trip = crate::read(&bytes).expect("read resaved DOCX");
        for (stream, _, name) in notes {
            assert_eq!(round_trip.note_streams.get(&stream).map(|stream| stream.name.as_str()), Some(name));
            assert!(
                round_trip.parts.iter().any(|(&id, part)| {
                    part.kind == wordcraft_doc::PartKind::Footnote
                        && round_trip.note_stream_of(id) == stream
                        && part.blocks.iter().filter_map(|block| block.as_para()).map(wordcraft_doc::Paragraph::plain_text).collect::<String>()
                            == name
                }),
                "the note text remains in its layer: {name}"
            );
        }
    }
}
