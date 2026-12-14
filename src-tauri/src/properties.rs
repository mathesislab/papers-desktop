//! What must hold for any text pasted or dropped, not only the examples of
//! each module's tests: the readers of a DOI, a link and a path never panic,
//! cut their text on its characters, and give a DOI that reads again as
//! itself. Texts are drawn from a few letters, white space, the marks of
//! links and paths, and characters of more than one byte. A failure prints
//! the smallest texts that make it.

use proptest::prelude::*;

use crate::fetch::{doi_of, link_doi, strip_suffix_ignore_case};
use crate::input::path_of;

const PIECES: &[&str] = &[
    "a", "B", "1", "2024", " ", "\n", ".", ",", "/", ":", "?", "#", "%", "%20", "'", "\"", "\\ ", "~", "é", "—",
    "😀", "e\u{301}", "İ", "ß", "10.", "10.1234/", "doi:", "DOI:", "https://doi.org/", "HTTP://DX.DOI.ORG/",
    "file://", "localhost", "/full", "/PDF", "/abs", "www.",
];

fn text() -> impl Strategy<Value = String> {
    proptest::collection::vec(proptest::sample::select(PIECES), 0..30).prop_map(|parts| parts.concat())
}

proptest! {
    #[test]
    fn a_doi_reads_again_as_itself(t in text()) {
        if let Some(doi) = doi_of(&t) {
            prop_assert!(doi.starts_with("10.") && !doi.contains(char::is_whitespace), "{doi}");
            prop_assert_eq!(doi_of(&doi), Some(doi.clone()));
        }
        if let Some(doi) = link_doi(&t) {
            prop_assert!(doi.starts_with("10."), "{doi}");
        }
    }

    #[test]
    fn a_suffix_stripped_leaves_the_start(t in text(), suffix in text()) {
        let rest = strip_suffix_ignore_case(&t, &suffix);
        prop_assert!(t.starts_with(rest) && rest.as_ptr() == t.as_ptr());
    }

    #[test]
    fn a_path_given_is_absolute(t in text()) {
        if let Some(path) = path_of(&t) {
            prop_assert!(path.is_absolute(), "{path:?}");
        }
    }
}
