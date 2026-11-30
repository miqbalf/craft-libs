//! Pasted HTML from other editors: the clipboard payloads in `tests/fixtures/clipboard/` (their
//! provenance is in its README) read as their text, run formatting and lists.

use craft_flow::{FBlock, Flow, Inline, ListInfo, Para};
use craft_html::doc::parse;

const FIX: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/tests/fixtures/clipboard/");

fn fixture(name: &str) -> String {
    std::fs::read_to_string(format!("{FIX}{name}")).unwrap_or_else(|e| panic!("{name}: {e}"))
}

fn paras(f: &Flow) -> Vec<&Para> {
    f.blocks.iter().filter_map(|b| if let FBlock::Para(p) = b { Some(p) } else { None }).collect()
}

fn text(p: &Para) -> String {
    p.inlines.iter().filter_map(|i| if let Inline::Text(t, _) = i { Some(t.as_str()) } else { None }).collect::<String>().trim().to_string()
}

/// The paragraph whose text is `start`, else the first that starts with it.
fn para<'a>(f: &'a Flow, start: &str) -> &'a Para {
    let all = paras(f);
    all.iter()
        .find(|p| text(p) == start)
        .or_else(|| all.iter().find(|p| text(p).starts_with(start)))
        .copied()
        .unwrap_or_else(|| panic!("no paragraph {start:?} in {f:#?}"))
}

fn list(f: &Flow, start: &str) -> Option<ListInfo> {
    para(f, start).list
}

/// The formatting of the text run `run`.
fn fmt_of<'a>(f: &'a Flow, run: &str) -> &'a craft_flow::Fmt {
    paras(f)
        .into_iter()
        .flat_map(|p| &p.inlines)
        .find_map(|i| if let Inline::Text(t, fmt) = i { t.contains(run).then_some(fmt) } else { None })
        .unwrap_or_else(|| panic!("no run {run:?}"))
}

/// Word's HTML clipboard format starts with a header of byte offsets: not text of the document.
/// Its list paragraphs (`mso-list`) are list items at their level, numbered as the page's
/// `@list` rule says, without the label text Word writes for browsers (`·`, `o`, `1)`).
#[test]
fn word_list_paragraphs_paste_as_lists_without_their_labels() {
    let f = parse(&fixture("word/upstream-ooxml/word-bullets.html"));
    let all: String = paras(&f).iter().map(|p| text(p) + "\n").collect();
    assert!(!all.contains("Version:") && !all.contains("StartHTML"), "the header isn't text: {all}");
    assert!(!all.contains('·') && !all.contains('§') && !all.contains("o\u{a0}"), "labels aren't text: {all}");
    assert_eq!(list(&f, "Before list"), None);
    let first = list(&f, "First bullet").expect("a list item");
    let nested = list(&f, "Nested bullet").expect("a list item");
    let deeper = list(&f, "Deeper bullet").expect("a list item");
    let back = list(&f, "Back to top").expect("a list item");
    assert!(!first.ordered && !nested.ordered && !deeper.ordered, "bulleted");
    assert!(nested.level > first.level && deeper.level > nested.level && back.level == first.level, "{first:?} {nested:?} {deeper:?} {back:?}");
    assert_eq!(first.list, back.list, "one list");
    assert_eq!(list(&f, "After list"), None);

    let f = parse(&fixture("word/upstream-ooxml/word-numbered.html"));
    let step = list(&f, "Step one").expect("a list item");
    let sub = list(&f, "Sub step a").expect("a list item");
    assert!(step.ordered && sub.ordered, "numbered: {step:?} {sub:?}");
    assert!(sub.level > step.level);
    for p in paras(&f) {
        assert!(!text(p).starts_with(['1', '2', 'a', 'b', 'i']), "labels aren't text: {:?}", text(p));
    }
}

/// A bullet Word draws with a picture is its label too.
#[test]
fn a_word_picture_bullet_is_not_pasted() {
    let html = "<p style='mso-list:l0 level1 lfo1'><![if !supportLists]><span style='mso-list:Ignore'><img width=9 height=9 src=\"data:image/png;base64,iVBORw0KGgoAAAANSUhEUgAAAAEAAAABCAYAAAAfFcSJAAAADUlEQVR42mP8z8BQDwAEhQGAhKmMIQAAAABJRU5ErkJggg==\"></span><![endif]>Item</p>";
    let f = parse(html);
    let p = para(&f, "Item");
    assert!(p.list.is_some());
    assert!(!p.inlines.iter().any(|i| matches!(i, Inline::Image(_))), "{p:?}");
}

/// Google Docs wraps its copy in `<b style="font-weight:normal">`, which isn't bold; its runs say
/// what they are in CSS (`font-weight:700`). Its list items state their level (`aria-level`).
#[test]
fn google_docs_formatting_and_list_levels() {
    // Its whitespace as Google Docs writes it (the fixture was pretty-printed).
    let raw = fixture("google-docs/upstream-mr0grog/lists.copy.html");
    let mut html = String::with_capacity(raw.len());
    for line in raw.lines() {
        html.push_str(line.trim());
    }
    let f = parse(&html);
    assert!(!fmt_of(&f, "This is a test of lists.").bold, "the wrapper isn't bold");
    assert!(list(&f, "This is a test").is_none());
    let top = list(&f, "A bulleted").expect("a list item");
    let with = list(&f, "With").expect("a list item");
    let and = list(&f, "And").expect("a list item");
    assert!(!top.ordered && with.level > top.level && and.level > with.level, "{top:?} {with:?} {and:?}");
    assert!(list(&f, "But numbered not bulleted!").is_some_and(|l| l.ordered && l.level > and.level));
    assert!(list(&f, "A numbered").is_some_and(|l| l.ordered));
    assert!(list(&f, "But bulleted not numbered!").is_some_and(|l| !l.ordered));

    let f = parse(
        r#"<meta charset="utf-8"><b style="font-weight:normal;" id="docs-internal-guid-0"><p dir="ltr"><span style="font-weight:700;font-style:italic;text-decoration:underline;vertical-align:super;">Up</span><span style="font-weight:400;font-style:normal;text-decoration:none;vertical-align:baseline;">flat</span></p><ul><li aria-level="1" style="list-style-type:disc"><p><span>one</span></p></li><li aria-level="2" style="list-style-type:decimal"><p><span>two</span></p></li></ul></b>"#,
    );
    let up = fmt_of(&f, "Up");
    assert!(up.bold && up.italic && up.underline && up.sup, "{up:?}");
    let flat = fmt_of(&f, "flat");
    assert!(!flat.bold && !flat.italic && !flat.underline && !flat.sup, "{flat:?}");
    // An item's own level and kind, even where the markup doesn't nest it.
    let (one, two) = (list(&f, "one").expect("a list item"), list(&f, "two").expect("a list item"));
    assert!(two.level > one.level && two.ordered && !one.ordered, "{one:?} {two:?}");
}

/// ONLYOFFICE writes `<b>`, `<i>` and `<u>` inside styled spans, real lists and `data:` pictures,
/// with `mso-*` declarations that mean nothing here.
#[test]
fn onlyoffice_copy_keeps_its_formatting_lists_and_picture() {
    let f = parse(&fixture("onlyoffice/oo10.0-copy.text_html.html"));
    let all: String = paras(&f).iter().map(|p| text(p) + "\n").collect();
    assert!(!all.contains("mso-") && !all.contains("docData"), "{all}");
    assert!(fmt_of(&f, "bold").bold && !fmt_of(&f, "bold").italic);
    assert!(fmt_of(&f, "italic").italic);
    assert!(fmt_of(&f, "underline").underline);
    let all3 = fmt_of(&f, "all three");
    assert!(all3.bold && all3.italic && all3.underline);
    let georgia = fmt_of(&f, "Georgia 9pt blue");
    assert_eq!(georgia.font.as_deref(), Some("Georgia"));
    assert!(georgia.size.is_some_and(|s| s < fmt_of(&f, "Plain, ").size.unwrap_or(0.0)), "smaller than the body text");
    assert!(georgia.color.is_some());
    assert!(fmt_of(&f, "example.com/craft").link.is_some());
    let nested = list(&f, "Nested bullet").expect("a list item");
    assert!(list(&f, "Bullet one").is_some_and(|l| !l.ordered && l.level < nested.level));
    assert!(list(&f, "Number one").is_some_and(|l| l.ordered));
    assert!(paras(&f).iter().any(|p| p.inlines.iter().any(|i| matches!(i, Inline::Image(_)))), "the picture");
}

/// LibreOffice writes run formatting as `<font face color size>` with CSS sizes.
#[test]
fn libreoffice_font_elements_carry_the_formatting() {
    let f = parse(&fixture("libreoffice/lo24.2-convert-embedimages.html"));
    let georgia = fmt_of(&f, "Georgia 9pt blue");
    assert_eq!(georgia.font.as_deref(), Some("Georgia"));
    assert!(georgia.color.is_some() && georgia.size.is_some());
    assert!(fmt_of(&f, "all three").bold);
    assert!(paras(&f).iter().any(|p| p.inlines.iter().any(|i| matches!(i, Inline::Image(_)))), "the embedded picture");
}

/// The number format of a list item's label, as text (`Decimal`, `LowerLetter`, …), and its
/// level text (`%2)`).
fn label_of(f: &Flow, start: &str) -> (String, String) {
    let li = list(f, start).unwrap_or_else(|| panic!("{start:?} is no list item"));
    let l = li.label.unwrap_or_else(|| panic!("{start:?} has no label: {li:?}"));
    (format!("{:?}", l.format), l.text(li.level))
}

/// Word's list levels keep their number format and the text around the number (`1)`, `a)`,
/// `(i)`), as the page's `@list` rules say (`mso-level-number-format`, `mso-level-text`).
#[test]
fn word_list_levels_keep_their_number_formats() {
    let f = parse(&fixture("word/upstream-ooxml/word-numbered.html"));
    assert_eq!(label_of(&f, "Step one"), ("Decimal".into(), "%1)".into()));
    assert_eq!(label_of(&f, "Sub step a"), ("LowerLetter".into(), "%2)".into()));
    assert_eq!(label_of(&f, "Sub sub step"), ("LowerRoman".into(), "%3)".into()));
    assert_eq!(label_of(&f, "Step two"), ("Decimal".into(), "%1)".into()));
    // Upper case, a prefix, and a level with no format of its own (decimal).
    let html = "<style>@list l0:level1 {mso-level-number-format:alpha-upper; mso-level-text:\"%1\\.\";}\n\
        @list l0:level2 {mso-level-number-format:roman-upper; mso-level-text:\"\\(%2\\)\";}\n\
        @list l0:level3 {mso-level-text:\"%3\\.\";}</style>\
        <p style='mso-list:l0 level1 lfo1'><![if !supportLists]><span style='mso-list:Ignore'>A.</span><![endif]>Upper</p>\
        <p style='mso-list:l0 level2 lfo1'><![if !supportLists]><span style='mso-list:Ignore'>(I)</span><![endif]>Roman</p>\
        <p style='mso-list:l0 level3 lfo1'><![if !supportLists]><span style='mso-list:Ignore'>1.</span><![endif]>Plain</p>";
    let f = parse(html);
    assert_eq!(label_of(&f, "Upper"), ("UpperLetter".into(), "%1.".into()));
    assert_eq!(label_of(&f, "Roman"), ("UpperRoman".into(), "(%2)".into()));
    assert_eq!(label_of(&f, "Plain"), ("Decimal".into(), "%3.".into()));
    // Bullets stay bullets.
    let f = parse(&fixture("word/upstream-ooxml/word-bullets.html"));
    let first = list(&f, "First bullet").expect("a list item");
    assert!(!first.ordered && first.label.is_none_or(|l| format!("{:?}", l.format) == "Bullet"), "{first:?}");
}

/// A list item's `list-style-type` (Google Docs, ONLYOFFICE, LibreOffice) is its number format.
#[test]
fn list_style_types_are_number_formats() {
    let raw = fixture("google-docs/upstream-mr0grog/lists.copy.html");
    let html: String = raw.lines().map(str::trim).collect();
    let f = parse(&html);
    let lower = paras(&f).into_iter().find(|p| p.list.and_then(|l| l.label).is_some_and(|l| format!("{:?}", l.format) == "LowerLetter"));
    assert!(lower.is_some(), "Google Docs' lower-alpha level keeps its letters");
    let f = parse("<ol><li style=\"list-style-type:upper-roman\">big</li><li style=\"list-style-type:lower-roman\">small</li></ol>");
    assert_eq!(label_of(&f, "big").0, "UpperRoman");
    assert_eq!(label_of(&f, "small").0, "LowerRoman");
    let f = parse("<ol style=\"list-style-type:upper-alpha\"><li>outer</li></ol>");
    assert_eq!(label_of(&f, "outer").0, "UpperLetter", "the list's own type");
}

/// A copy's HTML writes a level's number format where it isn't decimal, so the letters and
/// numerals come back when it is pasted (into another window, or another editor).
#[test]
fn number_formats_survive_a_copy() {
    let f = parse(
        "<ol><li>one</li><ol><li style=\"list-style-type:lower-alpha\">sub</li><ol><li style=\"list-style-type:lower-roman\">deep</li></ol></ol></ol>",
    );
    let html = craft_html::doc::export_flow(&f, "en");
    assert!(html.contains("list-style-type:lower-alpha") && html.contains("list-style-type:lower-roman"), "{html}");
    assert!(!html.contains("list-style-type:decimal"), "decimal is CSS's own: {html}");
    let back = parse(&html);
    assert_eq!(label_of(&back, "sub").0, "LowerLetter");
    assert_eq!(label_of(&back, "deep").0, "LowerRoman");
}
