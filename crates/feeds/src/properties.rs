//! What must hold for any text a feed, a page or a user may give, not only the
//! examples of each module's tests: the readers of HTML, DOIs, ISSNs, names
//! and queries never panic, cut their text on its characters, and give what
//! they promise (a DOI that is one, an ISSN in its form, a marked text that
//! is the text). Texts are drawn from a few letters, white space, the marks
//! of HTML and of links, and characters of more than one byte, so that tags,
//! entities, runs and character boundaries are all met. A failure prints the
//! smallest texts that make it.

use std::ops::Range;

use papers_core::Span;
use proptest::prelude::*;

use crate::journals::{issns_in, journal_key};
use crate::links::{Cited, cited};
use crate::normalize::{arxiv_id, canonical_doi, canonical_issn, dois_in, family_name, fold, page_key, title_key};
use crate::parse::{abstract_text, copernicus_byline, plain, split_authors};
use crate::view::overlay;

/// The pieces of a text of a feed's, a page's or a user's.
const PIECES: &[&str] = &[
    "a", "B", "ab", "1", "2024", " ", "\n", "\t", ",", ".", ";", ":", "-", "/", "?", "#", "=", "\"", "'", "(",
    ")", "<", ">", "&", "%", "%2F", "%41", "é", "—", "😀", "e\u{301}", "İ", "Æ", "ß", "<b>", "</b>", "<br />",
    "<p>", "</p>", "<a href=\"", "\">", "</a>", "&amp;", "&lt;", "&#x41;", "&#233;", "&nbsp;", "doi.org/",
    "https://doi.org/", "doi:", "10.", "10.1234/", "10.5194/tc-20-1-2026", "arXiv:", "2401.12345v2",
    "https://", "www.", "?utm_source=x", "1234-567X", "0022-1430", "Abstract", "and", "et al.",
];

fn text() -> impl Strategy<Value = String> {
    proptest::collection::vec(proptest::sample::select(PIECES), 0..40).prop_map(|parts| parts.concat())
}

/// Spans of a text, marked or not.
fn spans() -> impl Strategy<Value = Vec<Span>> {
    proptest::collection::vec((text(), any::<bool>()), 0..5)
        .prop_map(|pieces| pieces.into_iter().map(|(text, mark)| Span { text, mark }).collect())
}

/// Character boundaries of `s` chosen by `picks` (0 to 1), as ranges in
/// order or not.
fn ranges(s: &str, picks: &[(f64, f64)]) -> Vec<Range<usize>> {
    let bounds: Vec<usize> = s.char_indices().map(|(i, _)| i).chain([s.len()]).collect();
    let at = |pick: f64| bounds[((bounds.len() - 1) as f64 * pick) as usize];
    picks.iter().map(|&(a, b)| at(a.min(b))..at(a.max(b))).collect()
}

/// Whether `part` is a slice of `whole` (its very bytes), not a copy.
fn slice_of(part: &str, whole: &str) -> bool {
    let (p, w) = (part.as_ptr() as usize, whole.as_ptr() as usize);
    p >= w && p + part.len() <= w + whole.len()
}

/// A DOI as canonical: `10.`, a registrant, a `/`, lower case.
fn is_doi(doi: &str) -> bool {
    doi.starts_with("10.") && doi.contains('/') && doi.to_lowercase() == doi
}

/// White space collapsed: no run, none at the ends.
fn collapsed(s: &str) -> bool {
    s.split_whitespace().collect::<Vec<_>>().join(" ") == s
}

proptest! {
    #[test]
    fn marked_spans_are_the_text(spans in spans(), picks in proptest::collection::vec((0.0..=1.0, 0.0..=1.0), 0..4)) {
        let joined: String = spans.iter().map(|s| s.text.as_str()).collect();
        let ranges = ranges(&joined, &picks);
        let out = overlay(spans, &ranges);
        prop_assert_eq!(out.iter().map(|s| s.text.as_str()).collect::<String>(), joined);
        prop_assert!(out.windows(2).all(|w| w[0].mark != w[1].mark), "spans of a kind not joined");
    }

    #[test]
    fn the_readers_of_html_take_any_text(html in text()) {
        prop_assert!(collapsed(&plain(&html)));
        let _ = abstract_text(&html);
        if let Some((authors, abstract_)) = copernicus_byline(&html) {
            prop_assert!(authors.iter().all(|a| !a.is_empty() && a.trim() == a));
            prop_assert!(abstract_.is_none_or(|a| !a.is_empty()));
        }
        let authors = split_authors([html.as_str()]);
        prop_assert!(authors.iter().all(|a| !a.is_empty() && a.trim() == a));
    }

    #[test]
    fn a_doi_found_is_one(t in text()) {
        if let Some(doi) = canonical_doi(&t) {
            prop_assert!(is_doi(&doi), "{doi}");
        }
        for doi in dois_in(&t) {
            prop_assert!(is_doi(&doi), "{doi}");
        }
        let _ = arxiv_id(&t);
        let _ = page_key(&t);
    }

    #[test]
    fn an_issn_found_is_one(t in text()) {
        let form = |issn: &str| {
            let b = issn.as_bytes();
            b.len() == 9 && b[4] == b'-' && b[..4].iter().chain(&b[5..8]).all(u8::is_ascii_digit)
                && (b[8].is_ascii_digit() || b[8] == b'X')
        };
        if let Some(issn) = canonical_issn(&t) {
            prop_assert!(form(&issn), "{issn}");
            prop_assert_eq!(canonical_issn(&issn), Some(issn.clone()));
        }
        for issn in issns_in(&t) {
            prop_assert!(form(&issn), "{issn}");
        }
    }

    #[test]
    fn a_name_and_a_title_are_cut_from_them(t in text()) {
        if let Some(family) = family_name(&t) {
            prop_assert!(slice_of(family, &t) && !family.is_empty());
        }
        for key in [fold(&t), title_key(&t), journal_key(&t)] {
            prop_assert!(collapsed(&key), "{key:?}");
        }
        prop_assert_eq!(fold(&fold(&t)), fold(&t));
    }

    #[test]
    fn the_papers_a_page_cites_are_dois(html in text(), document in any::<bool>()) {
        for (cited, _) in cited(&html, document) {
            if let Cited::Doi(doi) = cited {
                prop_assert!(is_doi(&doi), "{doi}");
            }
        }
    }

    #[test]
    fn the_readers_of_a_query_take_any_text(q in text()) {
        let _ = crate::query::parse(&q);
        let _ = crate::search::ask(&q);
    }
}
