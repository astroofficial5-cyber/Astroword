# LibreOffice and DOCX indexes

LibreOffice can convert an active Word `INDEX` field to ordinary displayed paragraphs when it saves a DOCX. The document's `XE` entry fields can remain, but the saved index is no longer a live field and will not refresh automatically when entries change. Astroword's real DOCX → LibreOffice → DOCX integration test covers this behavior.

Astroword handles the possible static result conservatively:

- **Update Index** reports a warning when matching `XE` marks remain but the `INDEX` field is gone and generated-style index paragraphs follow the matching heading. It leaves those paragraphs untouched.
- **Insert Index** refuses to add a second index over that candidate and explains why. It does not delete the candidate because the paragraphs could be user-authored text.
- The surviving `XE` marks can be used to generate a new live index in Astroword after the author has reviewed the candidate and removed only the paragraphs they confirm are the old static index. Keep the `XE` marks; they are the source entries.

If the candidate's origin is uncertain, leave it in place and review it before rebuilding. A successful DOCX structural validation does not mean the index field is still dynamic.

Run the external-editor regression explicitly with:

```sh
cargo test -p wordcraft-engine --test libreoffice_roundtrip -- --ignored
```
