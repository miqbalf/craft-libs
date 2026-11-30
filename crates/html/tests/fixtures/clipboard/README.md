# Clipboard fixtures (CP-W0, 2026-11-30)

Real clipboard payloads from other editors, for the craft-html paste importer and
for WordCraft rich copy/paste (lanes CP-W1/W2/W6). No personal data. The full
report is `docs/superpowers/livepaste/CP-W0-report.md` in craft-office-nextcloud.

Captured on a Linux test host: Playwright 1.49.1 image, Chromium 131.0.6778.33 and
Firefox 132.0, **headful under Xvfb** (real X11 clipboard). A headless Chromium
re-run gave the same payloads (`chromium-api/results-chrhl-*.json`).

| Folder | Source | How it was made | Is it a live clipboard capture? |
|---|---|---|---|
| `onlyoffice/` | ONLYOFFICE Docs 10.0.0-169 (`onlyoffice/documentserver`, JWT off), run as a separate process | our own `probe/sample.docx` opened in the editor, Ctrl+A, Ctrl+C. `DataTransfer.setData` was hooked, so these are the exact strings ONLYOFFICE wrote. The paste side (Chromium) received them byte-identical | **yes** |
| `google-docs/upstream-mr0grog/` | `lists.copy.html` from [Mr0grog/google-docs-to-markdown](https://github.com/Mr0grog/google-docs-to-markdown/blob/08cb4c3f2851fd87f21bc7216529f1064d13d6fa/test/fixtures/lists.copy.html) (BSD-3-Clause, `LICENSE` here) | Their Playwright copy of a public Doc. **Pretty-printed and normalised** by their tool (guid zeroed, image `src` replaced by local files) | yes, but reformatted |
| `word/upstream-ooxml/` | MS Word 15 (Windows) CF_HTML, from [ChristopherVR/ooxml](https://github.com/ChristopherVR/ooxml/tree/b120499fd40737874002dd1fbfbc000b8bb97c57/src/core/docx/__fixtures__/clipboard) (Apache-2.0, `LICENSE` here) | Word COM automation + `Clipboard.GetData('HTML Format')`; the temp `file:///…/msohtmlclip1/` path was rewritten to `C:/Temp` by their script | yes (not by us); **no image sample** |
| `libreoffice/` | LibreOffice 24.2.7.2 | `soffice --headless --convert-to html` / `rtf` of `probe/sample.docx`, plus the `EmbedImages` HTML filter option | **no, a proxy** (file export, not the LO clipboard) |
| `screenshot/` | synthetic | `written.png` written with `navigator.clipboard.write([new ClipboardItem({'image/png': blob})])`; `chromium-paste-file0.png` is what the `paste` event file returned (same size, **re-encoded bytes**) | yes (synthetic source) |
| `chromium-api/` | probe results (JSON) | Types, `items`, `files`, `clipboard.read()` results, async-write errors, for every case. Data is cut to the first 300 chars | — |
| `probe/` | the probe itself | `probe.mjs` (Playwright), `capture.html`, `oo.html`, sample source | — |

Regenerate: `probe/make-fixtures.sh` (Linux host with Docker). `probe/gen_inputs.py`
writes our own inputs (`sample-source.html`, `screenshot.png`); LibreOffice turns the HTML
into `probe/sample.docx`, which both LibreOffice and ONLYOFFICE then export / copy.

A live Google Docs copy (two public test documents) was also observed; the payload is
not committed (third-party document content), only described in the CP-W0 report. It
matched the upstream fixture shape: `docs-internal-guid` wrapper, inline span CSS, plus
the two Docs-specific clipboard types listed below.

Not captured: MS Word with images, Google Docs with images, the LibreOffice live
clipboard, Safari, macOS/Windows clipboards.

## Key markers (for the importer)

- **ONLYOFFICE**: types `text/plain`, `text/html`, `text/x-custom`. The first
  block element has `class="docData;DOCY;v5;<len>;<base64>"` (its own model);
  `text/x-custom` is `asc_internalData2;docData;DOCY;v5;…`. No `<html>`/`<body>`
  wrapper, no `<style>`; every run is `<span style="font-family:'X';font-size:Npt;color:#rrggbb;mso-style-textfill-fill-color:…">`
  with `<b>/<i>/<u>` inside. Lists are real `<ul>/<ol>` with
  `<li style="list-style-type: disc|decimal">` and nested `<ul>`. Images are
  `<img src="data:image/png;base64,…">`. Many `mso-*` properties (ignore).
- **Google Docs**: types `text/html`, `text/plain`,
  `application/x-vnd.google-docs-document-slice-clip+wrapped` (JSON),
  `application/x-vnd.google-docs-internal-clip-id` (Chromium only). HTML starts
  `<meta charset="utf-8"><b style="font-weight:normal;" id="docs-internal-guid-…">`;
  runs use `font-weight:700`/`400`, `font-style:italic`,
  `text-decoration:underline|line-through`, `vertical-align:super|sub`; lists
  use `<li aria-level="N" style="list-style-type:…">`; tables have
  `<colgroup>`, inline borders in pt.
- **Word**: CF_HTML header (`Version:1.0`, `StartHTML:`…), `<!--StartFragment-->`,
  `xmlns:w="urn:schemas-microsoft-com:office:word"`, `<meta name=ProgId content=Word.Document>`,
  a `<style>` with `@list l0:level1 {…}` rules, `class=MsoNormal`/`MsoListParagraphCxSp*`,
  list items as `<p style='mso-list:l0 level1 lfo1'>` with the bullet text in
  `<![if !supportLists]>…<span style='mso-list:Ignore'>·</span>…<![endif]>`,
  `<o:p>`, unquoted attribute values.
- **LibreOffice** (proxy): a `<style>` sheet with `p.western`, `h1.western`;
  `<font face color size>` tags for run formatting; images as sidecar files, or
  `data:` with `EmbedImages`.
