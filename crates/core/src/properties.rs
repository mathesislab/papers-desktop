//! What must hold for any text a user may have, not only the examples of each
//! module's tests: the readers of BibTeX give spans inside the text and on its
//! characters, the writers give BibTeX that reads again, and the readers of a
//! query, a reference or a tag never panic and cut their text on its
//! characters. Texts are drawn from a few letters, white space, the marks of
//! BibTeX and LaTeX, and characters of more than one byte (with combining
//! marks, and letters whose lower case is longer), so that runs, tokens and
//! character boundaries are all met. A failure prints the smallest texts that
//! make it.

use std::collections::BTreeSet;
use std::ops::Range;
use std::path::{Path, PathBuf};

use proptest::prelude::*;

use crate::fields::clean_doi;
use crate::query::{self, Query, Schema};
use crate::reference::Reference;
use crate::tag::{branch, parents, under};
use crate::text::{Matching, Text};
use crate::{Library, bib, entry_keys, with_files, without_files, year_range};

/// The pieces of a text of the user's.
const PIECES: &[&str] = &[
    "a", "b", "ab", "Z", "1", "2024", " ", "\n", ",", ".", "-", "/", ":", "{", "}", "\\", "@", "=", "\"", "%",
    "#", "<", ">", "&", ";", "é", "—", "😀", "e\u{301}", "İ", "Æ", "ß", "10.", "and", "doi:",
];

/// A text of the user's: letters, white space, the marks of BibTeX, LaTeX
/// and HTML, and characters of two, three and four bytes.
fn text() -> impl Strategy<Value = String> {
    proptest::collection::vec(proptest::sample::select(PIECES), 0..40).prop_map(|parts| parts.concat())
}

/// A text with the pieces of BibTeX's entries among the others: entries, cut
/// or whole, are met.
fn bibtex() -> impl Strategy<Value = String> {
    let pieces = prop_oneof![
        3 => proptest::sample::select(PIECES).prop_map(String::from),
        1 => proptest::sample::select(&[
            "@article{", "@misc{k,", "@string{s = {x}}", "title = ", "author = ", "file = ", "year = {2001}",
            "}\n", ",\n", "@comment{", "@preamble{",
        ][..])
        .prop_map(String::from),
    ];
    proptest::collection::vec(pieces, 0..40).prop_map(|parts| parts.concat())
}

/// A value of a field that reads: no braces, quotes, backslash or `#` of
/// its own.
fn value() -> impl Strategy<Value = String> {
    text().prop_map(|t| t.replace(['{', '}', '"', '\\', '#', '@', '%'], ""))
}

/// One entry that reads, with a `file` field or not.
fn entry() -> impl Strategy<Value = String> {
    (value(), value(), proptest::option::of(value()), any::<bool>()).prop_map(|(title, author, file, quoted)| {
        let delimit = |v: &str| if quoted { format!("\"{v}\"") } else { format!("{{{v}}}") };
        let mut fields = vec![format!("  title = {}", delimit(&title)), format!("  author = {{{author}}}")];
        if let Some(file) = file {
            fields.push(format!("  file = {{:{}.pdf:pdf}}", file.replace([':', ';'], "")));
        }
        format!("@article{{key1,\n{}\n}}", fields.join(",\n"))
    })
}

fn on_chars(s: &str, r: &Range<usize>) -> bool {
    r.start <= r.end && r.end <= s.len() && s.is_char_boundary(r.start) && s.is_char_boundary(r.end)
}

/// Whether `part` is a slice of `whole` (its very bytes), not a copy.
fn slice_of(part: &str, whole: &str) -> bool {
    let (p, w) = (part.as_ptr() as usize, whole.as_ptr() as usize);
    p >= w && p + part.len() <= w + whole.len()
}

proptest! {
    #[test]
    fn the_entries_of_a_bib_lie_on_its_text(src in bibtex()) {
        let Ok(parsed) = bib::parse(Path::new("/lib/x.bib"), &src) else {
            return Ok(());
        };
        let mut after = 0;
        for e in &parsed.entries {
            prop_assert!(on_chars(&src, &e.span), "{:?}", e.span);
            prop_assert_eq!(&src[e.span.clone()], e.raw.as_str());
            prop_assert!(after <= e.span.start, "entries out of order or overlapping");
            prop_assert_eq!(e.line, src[..e.span.start].matches('\n').count() + 1);
            after = e.span.end;
        }
        for d in &parsed.dropped {
            prop_assert!(d.at <= src.len() && src.is_char_boundary(d.at), "{d:?}");
        }
    }

    #[test]
    fn the_writers_take_any_text(src in bibtex(), file in value()) {
        let _ = entry_keys(&src);
        let _ = without_files(&src);
        let _ = with_files(&src, &[PathBuf::from(file)]);
    }

    #[test]
    fn an_entry_without_its_files_reads_and_has_none(src in entry(), file in value()) {
        let without = without_files(&src).unwrap();
        prop_assert_eq!(entry_keys(&without).unwrap(), ["key1"]);
        prop_assert!(!without.to_lowercase().contains("file ="), "{without}");
        prop_assert_eq!(without_files(&without).unwrap(), without.clone());
        // a file linked, then taken away again
        let path = PathBuf::from(format!("/papers/{}.pdf", file.replace([':', ';'], "")));
        let with = with_files(&without, &[path]).unwrap();
        prop_assert_eq!(entry_keys(&with).unwrap(), ["key1"]);
        prop_assert_eq!(without_files(&with).unwrap(), without);
    }

    #[test]
    fn the_spans_of_a_text_are_the_text(t in text(), pick in proptest::collection::vec(any::<bool>(), 0..40)) {
        let shown = Text::new(&t);
        let all = shown.find("", Matching::WordStart);
        let marked: BTreeSet<usize> = all.iter().zip(&pick).filter(|(_, p)| **p).map(|(i, _)| *i).collect();
        let spans = shown.spans(&marked);
        prop_assert_eq!(spans.iter().map(|s| s.text.as_str()).collect::<String>(), t.clone());
        prop_assert_eq!(spans.iter().filter(|s| s.mark).count(), marked.len());
    }

    #[test]
    fn the_readers_of_a_query_take_any_text(q in text()) {
        let _ = Query::parse(&q, Schema::default());
        let _ = Query::written(&q, Schema::default());
        let _ = query::parse(&q);
        if let Some(years) = year_range(&q) {
            prop_assert!(years.start() <= years.end());
        }
    }

    #[test]
    fn a_reference_has_a_doi_and_years_that_are_ones(r in text()) {
        let reference = Reference::parse(&r);
        if let Some(doi) = &reference.doi {
            prop_assert!(doi.starts_with("10.") && !doi.contains(char::is_whitespace), "{doi}");
        }
        prop_assert!(reference.years.iter().all(|y| (1800..=2100).contains(y)));
    }

    #[test]
    fn the_parts_of_a_tag_are_cut_from_it(tag in text(), parent in text()) {
        for p in parents(&tag).chain(branch(&tag)) {
            prop_assert!(slice_of(p, &tag) && tag.starts_with(p));
        }
        for p in parents(&tag) {
            if let Some(rest) = under(&tag, p) {
                prop_assert!(slice_of(rest, &tag) && tag.ends_with(rest));
            }
        }
        if let Some(rest) = under(&tag, &parent) {
            prop_assert!(slice_of(rest, &tag) && tag.ends_with(rest));
        }
    }

    #[test]
    fn a_clean_doi_ends_the_doi(doi in text(), prefix in proptest::sample::select(&["", "doi:", "https://doi.org/", "HTTP://DX.DOI.ORG/"][..])) {
        let given = format!("{prefix}{doi}");
        let clean = clean_doi(given.clone());
        prop_assert!(given.ends_with(&clean), "{clean}");
    }

    #[test]
    fn the_title_of_a_hit_is_the_title(titles in proptest::collection::vec(value(), 1..5), q in text()) {
        let dir = tempfile::tempdir().unwrap();
        let bib = dir.path().join("x.bib");
        let entries: Vec<String> = (titles.iter().enumerate())
            .map(|(i, t)| format!("@article{{k{i}, title = {{{t}}}, author = {{{t} and B}}, year = {{2001}}}}"))
            .collect();
        std::fs::write(&bib, entries.join("\n\n")).unwrap();
        let library = Library::load(std::slice::from_ref(&bib)).unwrap();
        let _ = library.matching(&q, Matching::WordStart);
        let found = [library.search(&q, Matching::WordStart, 10), library.closest(&q, 10)];
        for hit in found.iter().flat_map(|f| &f.hits) {
            let title: String = hit.title.iter().map(|s| s.text.as_str()).collect();
            prop_assert_eq!(title, hit.item.title.clone());
        }
    }
}
