use std::path::{Path, PathBuf};

use papers_core::{Cite, Error, Library, Matching, Span};

fn fixture(name: &str) -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("tests/fixtures")
        .join(name)
}

fn library() -> Library {
    Library::load(&[fixture("library.bib")]).unwrap()
}

fn keys(lib: &Library, query: &str) -> Vec<String> {
    keys_with(lib, query, Matching::WordStart)
}

fn keys_with(lib: &Library, query: &str, matching: Matching) -> Vec<String> {
    let found = lib.search(query, matching, 50);
    found.hits.into_iter().map(|h| h.item.key).collect()
}

/// Spans written out, the marked ones in *stars*.
fn marked(spans: &[Span]) -> String {
    spans
        .iter()
        .map(|s| {
            if s.mark {
                format!("*{}*", s.text)
            } else {
                s.text.clone()
            }
        })
        .collect()
}

#[test]
fn items() {
    let lib = library();
    assert_eq!(lib.len(), 8);

    let it = lib.get("feldmann2017").unwrap();
    assert_eq!(
        it.title,
        "From cyclic ice streaming to Heinrich-like events"
    );
    assert_eq!(it.authors, ["Johannes Feldmann", "Anders Levermann"]);
    assert_eq!(it.subtitle, "Feldmann & Levermann · 2017 · The Cryosphere");
    assert_eq!(
        it.files,
        [PathBuf::from("/library/feldmann_and_levermann_2017.pdf")]
    );

    // relative links are relative to the .bib file
    let it = lib.get("robinson2012").unwrap();
    assert_eq!(
        it.files,
        [
            PathBuf::from("/library/robinson_et_al_2012.pdf"),
            fixture("papers/robinson_et_al_2012--supp.pdf"),
        ]
    );
    assert_eq!(it.bib, fixture("library.bib"));
    assert_eq!(lib.get("muller2020").unwrap().authors, ["Anna Müller"]);

    let it = lib.get("vandenbroeke2009").unwrap();
    // a doi.org link is a DOI
    assert_eq!(it.doi.as_deref(), Some("10.1126/science.1178176"));
    assert_eq!(it.authors[0], "Michiel van den Broeke");
    assert_eq!(it.subtitle, "van den Broeke et al. · 2009 · Science");
    assert_eq!(it.keywords, ["greenland", "mass balance"]);

    assert_eq!(lib.get("muller2020").unwrap().year, Some(2020));
    assert_eq!(lib.get("ipcc2021").unwrap().subtitle, "IPCC · 2021");

    // editors stand in for missing authors; "None" is no year
    let it = lib.get("smith_handbook").unwrap();
    assert_eq!(it.subtitle, "Smith");
    assert_eq!(it.year, None);

    // no title: the key stands in
    let it = lib.get("10.1002/xyz.123").unwrap();
    assert_eq!(it.title, "10.1002/xyz.123");
    assert_eq!(it.subtitle, "");
}

#[test]
fn every_term_must_match() {
    let lib = library();
    assert_eq!(keys(&lib, "robinson 2012"), ["robinson2012"]);
    assert_eq!(keys(&lib, "greenland 2009"), ["vandenbroeke2009"]);
    assert!(keys(&lib, "robinson nonexistent").is_empty());
    assert!(keys(&lib, "  ").is_empty());
}

#[test]
fn newest_first() {
    let lib = library();
    assert_eq!(keys(&lib, "robinson"), ["calov2015", "robinson2012"]);
    assert_eq!(
        keys(&lib, "greenland"),
        ["calov2015", "robinson2012", "vandenbroeke2009"]
    );
    assert_eq!(
        keys(&lib, "climate"),
        ["ipcc2021", "calov2015", "robinson2012"]
    );
}

#[test]
fn word_start() {
    let lib = library();
    assert_eq!(keys(&lib, "broeke"), ["vandenbroeke2009"]);
    assert_eq!(keys(&lib, "van den broeke"), ["vandenbroeke2009"]);
    assert_eq!(keys(&lib, "muller"), ["muller2020"]);
    assert_eq!(keys(&lib, "Müller"), ["muller2020"]);
    assert_eq!(keys(&lib, "feld"), ["feldmann2017"]);
    assert_eq!(keys(&lib, "heinrich-like"), ["feldmann2017"]);
    assert_eq!(keys(&lib, "mass balance"), ["vandenbroeke2009"]);
    // not inside words, unless asked
    assert!(keys(&lib, "stability").is_empty());
    assert_eq!(
        keys_with(&lib, "stability", Matching::InsideWords),
        ["robinson2012"]
    );
    assert!(keys_with(&lib, "ab", Matching::InsideWords).is_empty());
}

#[test]
fn fields() {
    let lib = library();
    assert_eq!(keys(&lib, "author:robinson"), ["calov2015", "robinson2012"]);
    assert_eq!(keys(&lib, "first:robinson"), ["robinson2012"]);
    assert_eq!(keys(&lib, "f:calov"), ["calov2015"]);
    assert_eq!(
        keys(&lib, "a:robinson a:calov"),
        ["calov2015", "robinson2012"]
    );
    assert_eq!(
        keys(&lib, "title:greenland"),
        ["calov2015", "robinson2012", "vandenbroeke2009"]
    );
    assert_eq!(keys(&lib, "t:climate"), ["ipcc2021"]);
    assert_eq!(keys(&lib, "journal:nature"), ["muller2020", "robinson2012"]);
    assert_eq!(keys(&lib, "j:nature y:2012"), ["robinson2012"]);
    assert_eq!(keys(&lib, "tag:greenland"), ["vandenbroeke2009"]);
    // a whole tag, not its first word
    assert!(keys(&lib, "tag:mass").is_empty());
    assert!(keys(&lib, "tag:greenland a:robinson").is_empty());
    assert_eq!(keys(&lib, "key:robinson"), ["robinson2012"]);
    assert_eq!(keys(&lib, "k:smith"), ["smith_handbook"]);
    assert_eq!(keys(&lib, "has:pdf"), ["feldmann2017", "robinson2012"]);
    assert_eq!(keys(&lib, "has:pages"), ["robinson2012"]);
    assert_eq!(
        keys(&lib, "greenland -has:pdf"),
        ["calov2015", "vandenbroeke2009"]
    );
    assert!(keys(&lib, "has:abstract").is_empty());
    // the field of a filter only
    assert!(keys(&lib, "author:greenland").is_empty());
    assert!(keys(&lib, "title:robinson").is_empty());
}

#[test]
fn tags() {
    let lib = library();
    // the whole tag, not the start of a word or of a tag
    assert_eq!(keys(&lib, "tag:ice"), ["feldmann2017"]);
    assert_eq!(keys(&lib, "tag:ice-review"), ["feldmann2017"]);
    assert!(keys(&lib, "tag:review").is_empty());
    assert!(keys(&lib, "tag:gree").is_empty());
    assert!(keys(&lib, "tag:balance").is_empty());
    // a quoted tag has its spaces
    assert_eq!(keys(&lib, r#"tag:"mass balance""#), ["vandenbroeke2009"]);
    assert!(keys(&lib, r#"tag:"mass""#).is_empty());
    // * is any run of characters: prefix, suffix, contains, inside
    assert_eq!(keys(&lib, "tag:mass*"), ["vandenbroeke2009"]);
    assert_eq!(keys(&lib, "tag:ice*"), ["feldmann2017"]);
    assert_eq!(keys(&lib, "tag:*review"), ["feldmann2017"]);
    assert_eq!(keys(&lib, "tag:*balance"), ["vandenbroeke2009"]);
    assert_eq!(keys(&lib, r#"tag:"*ss ba*""#), ["vandenbroeke2009"]);
    assert_eq!(keys(&lib, "tag:*een*"), ["vandenbroeke2009"]);
    assert_eq!(keys(&lib, "tag:g*d"), ["vandenbroeke2009"]);
    assert!(keys(&lib, "tag:*xyz*").is_empty());
    assert!(keys(&lib, "tag:g*g").is_empty());
    // any tag
    assert_eq!(
        keys(&lib, "tag:*"),
        ["muller2020", "feldmann2017", "vandenbroeke2009"]
    );
    // case and diacritics do not count
    assert_eq!(keys(&lib, "tag:GREENLAND"), ["vandenbroeke2009"]);
    assert_eq!(keys(&lib, r#"tag:"Mass Balance""#), ["vandenbroeke2009"]);
    assert_eq!(keys(&lib, "tag:hysterese"), ["muller2020"]);
    assert_eq!(keys(&lib, "tag:HYSTÉRÈSE"), ["muller2020"]);
    // excluded
    assert!(keys(&lib, "tag:ice* -tag:ice-review").is_empty());
    assert_eq!(
        keys(&lib, "greenland -tag:greenland"),
        ["calov2015", "robinson2012"]
    );
    assert_eq!(
        keys(&lib, "tag:* -tag:*review"),
        ["muller2020", "vandenbroeke2009"]
    );
    // an excluded tag is the whole tag too
    assert_eq!(lib.search("-tag:ice", Matching::WordStart, 50).total, 7);
    assert_eq!(
        keys(&lib, "tag:* -tag:ice-rev -tag:mass"),
        ["muller2020", "feldmann2017", "vandenbroeke2009"]
    );
    // the matching setting is not for tags
    assert!(keys_with(&lib, "tag:ice-rev", Matching::InsideWords).is_empty());
    assert!(keys_with(&lib, "tag:mass", Matching::InsideWords).is_empty());
    assert_eq!(
        keys_with(&lib, "tag:ice", Matching::InsideWords),
        ["feldmann2017"]
    );
    // a word without tag: still finds a tag loosely
    assert_eq!(keys(&lib, "review"), ["feldmann2017"]);
    assert_eq!(keys(&lib, "mass"), ["vandenbroeke2009"]);
}

#[test]
fn nested_tags() {
    let lib = Library::load(&[fixture("nested.bib")]).unwrap();
    // a tag finds the tags under it, but not "climate-review"
    assert_eq!(keys(&lib, "tag:climate"), ["a2020", "b2019", "c2018"]);
    assert_eq!(keys(&lib, "tag:climate/amoc"), ["a2020", "b2019", "c2018"]);
    assert_eq!(keys(&lib, "tag:Climate/AMOC/tipping"), ["a2020"]);
    assert_eq!(keys(&lib, "tag:climate-review"), ["c2018", "d2017"]);
    // a tag under a tag is not that tag, and a part of a tag is not a tag
    assert!(keys(&lib, "tag:tipping").is_empty());
    assert!(keys(&lib, "tag:amoc").is_empty());
    assert_eq!(keys(&lib, "tag:ocean"), ["c2018"]);
    // wildcards take a parent as well
    assert_eq!(
        keys(&lib, "tag:clim*"),
        ["a2020", "b2019", "c2018", "d2017"]
    );
    assert_eq!(keys(&lib, "tag:*amoc"), ["a2020", "b2019", "c2018"]);
    assert_eq!(keys(&lib, "tag:climate/*"), ["a2020", "b2019", "c2018"]);
    // excluding a tag excludes its subtree
    assert_eq!(keys(&lib, "-tag:climate"), ["d2017"]);
    assert_eq!(keys(&lib, "tag:clim* -tag:climate/amoc"), ["d2017"]);
}

#[test]
fn years() {
    let lib = library();
    assert_eq!(keys(&lib, "year:2012"), ["robinson2012"]);
    assert_eq!(keys(&lib, "year:2010-2016"), ["calov2015", "robinson2012"]);
    assert_eq!(keys(&lib, "year:2020-"), ["ipcc2021", "muller2020"]);
    assert_eq!(keys(&lib, "y:-2009"), ["vandenbroeke2009"]);
    assert_eq!(
        keys(&lib, "y:201"),
        ["feldmann2017", "calov2015", "robinson2012"]
    );
    assert!(keys(&lib, "year:abc").is_empty());
    assert_eq!(
        keys(&lib, "y:2012,2020-"),
        ["ipcc2021", "muller2020", "robinson2012"]
    );
    assert_eq!(keys(&lib, "y:2010-2016 -y:2015,2016"), ["robinson2012"]);
}

#[test]
fn phrases() {
    let lib = library();
    assert_eq!(
        keys(&lib, r#"title:"ice sheet""#),
        ["muller2020", "calov2015", "robinson2012"]
    );
    assert!(keys(&lib, r#""sheet ice""#).is_empty());
    assert_eq!(keys(&lib, r#"a:"van den""#), ["vandenbroeke2009"]);
}

#[test]
fn doi() {
    let lib = library();
    assert_eq!(keys(&lib, "10.5194/tc-11"), ["feldmann2017"]);
    assert_eq!(keys(&lib, "10.5194"), ["feldmann2017"]);
    assert_eq!(
        keys(&lib, "https://doi.org/10.1038/nclimate1449"),
        ["robinson2012"]
    );
    assert_eq!(keys(&lib, "doi:nclimate"), ["robinson2012"]);
    assert_eq!(keys(&lib, "10.1002/xyz.123"), ["10.1002/xyz.123"]);
    assert_eq!(keys(&lib, "nclimate1449"), ["robinson2012"]);
}

#[test]
fn marks() {
    let lib = library();
    let hit = |query: &str| lib.search(query, Matching::WordStart, 1).hits.remove(0);

    let h = hit("greenland robinson 2012");
    assert_eq!(
        marked(&h.title),
        "Multistability and critical thresholds of the *Greenland* ice sheet"
    );
    assert_eq!(
        marked(&h.subtitle),
        "*Robinson* et al. · *2012* · Nature Climate Change"
    );
    assert_eq!(h.authors, [true, false, false]);

    // a co-author behind "et al."
    let h = hit("first:robinson calov");
    assert_eq!(
        marked(&h.subtitle),
        "*Robinson* *et al.* · 2012 · Nature Climate Change"
    );
    assert_eq!(h.authors, [true, true, false]);

    // whole words, and both of two authors
    let h = hit("feldm leverm");
    assert_eq!(
        marked(&h.subtitle),
        "*Feldmann* & *Levermann* · 2017 · The Cryosphere"
    );
    let h = hit("j:clim y:2012");
    assert_eq!(
        marked(&h.subtitle),
        "Robinson et al. · *2012* · Nature *Climate* Change"
    );

    let h = hit("muller");
    assert_eq!(marked(&h.subtitle), "*Müller* · 2020 · Nature");
    let h = hit(r#""ice sheet" y:2020"#);
    assert_eq!(marked(&h.title), "*Ice* *sheet* hysteresis");
}

#[test]
fn excluded() {
    let lib = library();
    assert_eq!(keys(&lib, "greenland -robinson"), ["vandenbroeke2009"]);
    assert_eq!(
        keys(&lib, "greenland -y:2012"),
        ["calov2015", "vandenbroeke2009"]
    );
    assert_eq!(keys(&lib, "a:robinson -f:robinson"), ["calov2015"]);
    assert_eq!(
        keys(&lib, r#"greenland -"ice sheet""#),
        ["vandenbroeke2009"]
    );
    // only exclusions: everything else
    assert_eq!(lib.search("-greenland", Matching::WordStart, 50).total, 5);
    // an excluded word is not marked
    let found = lib.search("calov -multistability", Matching::WordStart, 1);
    assert_eq!(
        marked(&found.hits[0].title),
        "Greenland ice sheet simulations"
    );
}

#[test]
fn year_counts() {
    let lib = library();
    let years = |query: &str| -> Vec<(i32, usize, bool)> {
        let found = lib.search(query, Matching::WordStart, 50);
        found
            .years
            .into_iter()
            .map(|y| (y.year, y.count, y.selected))
            .collect()
    };
    let span = |selected: &dyn Fn(i32) -> bool| -> Vec<(i32, usize, bool)> {
        (2009..=2015)
            .map(|y| (y, usize::from([2009, 2012, 2015].contains(&y)), selected(y)))
            .collect()
    };
    // from the first year to the last, the years without a match included
    assert_eq!(years("greenland"), span(&|_| true));
    // counted before the year filters, which select the years
    assert_eq!(years("greenland y:2015"), span(&|y| y == 2015));
    assert_eq!(years("greenland y:2010-"), span(&|y| y >= 2010));
    assert_eq!(years("greenland -y:2012"), span(&|y| y != 2012));
    assert_eq!(
        years("greenland y:2009,2015"),
        span(&|y| y == 2009 || y == 2015)
    );
    assert_eq!(
        years("greenland -y:2009,2015"),
        span(&|y| ![2009, 2015].contains(&y))
    );
    assert_eq!(
        lib.search("greenland y:2015", Matching::WordStart, 50)
            .total,
        1
    );
    // no year, no count
    assert!(years("k:smith").is_empty());
}

#[test]
fn total_and_limit() {
    let lib = library();
    let found = lib.search("greenland", Matching::WordStart, 1);
    assert_eq!((found.hits.len(), found.total), (1, 3));
}

#[test]
fn cite_and_link() {
    let lib = library();
    let it = lib.get("robinson2012").unwrap();
    assert_eq!(it.cite(Cite::Key), "robinson2012");
    assert_eq!(it.cite(Cite::Pandoc), "[@robinson2012]");
    assert_eq!(it.cite(Cite::Latex), "\\cite{robinson2012}");
    assert_eq!(it.link().unwrap(), "https://doi.org/10.1038/nclimate1449");
    assert_eq!(lib.get("smith_handbook").unwrap().link(), None);
}

#[test]
fn abstracts() {
    let lib = Library::load(&[fixture("abstract.bib")]).unwrap();
    assert_eq!(keys(&lib, "abs:greenland"), ["levermann2013"]);
    assert_eq!(keys(&lib, r#"abstract:"ice sheets""#), ["levermann2013"]);
    assert_eq!(keys(&lib, "-abs:greenland"), ["winkelmann2015"]);
    // plain words do not search the abstract
    assert!(keys(&lib, "greenland").is_empty());
    assert_eq!(keys(&lib, "has:abstract"), ["levermann2013"]);
    // the abstract is not shown in a hit
    let found = lib.search("abs:millennia", Matching::WordStart, 1);
    assert_eq!(
        marked(&found.hits[0].title),
        "The multimillennial sea-level commitment of global warming"
    );
}

#[test]
fn several_files() {
    let lib = Library::load(&[fixture("library.bib"), fixture("other.bib")]).unwrap();
    assert_eq!(lib.len(), 10);
    assert_eq!(lib.bibs(), [fixture("library.bib"), fixture("other.bib")]);
    // a key in two files: numbered ids, in the order of the files
    assert!(lib.get("robinson2012").is_none());
    assert_eq!(
        lib.get("robinson2012#1").unwrap().bib,
        fixture("library.bib")
    );
    let other = lib.get("robinson2012#2").unwrap();
    assert_eq!(other.key, "robinson2012");
    assert_eq!(other.files, [PathBuf::from("/elsewhere/robinson2012.pdf")]);
    assert_eq!(other.container.as_deref(), Some("Nat. Clim. Change"));
    assert_eq!(
        lib.get("beckmann2019").unwrap().subtitle,
        "Beckmann & Perrette · 2019 · EGU General Assembly"
    );
}

#[test]
fn find_and_hit() {
    let lib = library();
    let item = lib.find(&fixture("library.bib"), "robinson2012").unwrap();
    assert_eq!(item.id, "robinson2012");
    assert!(lib.find(&fixture("other.bib"), "robinson2012").is_none());
    let hit = lib.hit("robinson2012").unwrap();
    assert_eq!(marked(&hit.title), item.title);
    assert!(hit.subtitle.iter().all(|s| !s.mark));
    assert!(lib.hit("nothing").is_none());
}

#[test]
fn closest() {
    let lib = library();
    let closest = |reference: &str| -> Vec<String> {
        let found = lib.closest(reference, 50);
        found.hits.into_iter().map(|h| h.item.key).collect()
    };
    // the entry of the DOI only
    assert_eq!(
        closest("Robinson et al., Nature Climate Change, doi:10.1038/nclimate1449."),
        ["robinson2012"]
    );
    assert_eq!(
        closest("see https://doi.org/10.1002/XYZ.123"),
        ["10.1002/xyz.123"]
    );
    // without a DOI, or with one not in the library: by the words
    let reference = "Robinson, A., Calov, R., and Ganopolski, A.: Multistability and \
                     critical thresholds of the Greenland ice sheet, Nat. Clim. Change, 2, \
                     429–432, 2012.";
    assert_eq!(closest(reference), ["robinson2012", "calov2015"]);
    assert_eq!(
        closest(&format!("{reference} doi:10.9999/elsewhere")),
        ["robinson2012", "calov2015"]
    );
    assert_eq!(
        closest(
            "Broeke, M. van den, et al. 2009: Partitioning recent Greenland mass loss. Science"
        ),
        ["vandenbroeke2009"]
    );
    assert!(closest("A completely different paper about lakes, 1999").is_empty());
    // the words found are marked
    let hit = lib.closest(reference, 1).hits.remove(0);
    assert_eq!(
        marked(&hit.title),
        "*Multistability* and *critical* *thresholds* of the *Greenland* *ice* *sheet*"
    );
    assert_eq!(
        marked(&hit.subtitle),
        "*Robinson* *et al.* · *2012* · *Nature* *Climate* *Change*"
    );
}

#[test]
fn bibtex() {
    let lib = library();
    // as written in the file
    let raw = lib.raw("robinson2012").unwrap();
    assert!(raw.starts_with("@article{robinson2012,\n author = {Robinson, Alexander"));
    assert!(raw.ends_with("year = {2012}\n}"), "{raw:?}");
    // formatted
    let bibtex = lib.bibtex("muller2020").unwrap();
    assert!(bibtex.starts_with("@article{muller2020,"), "{bibtex}");
    assert!(bibtex.contains("Nature"), "{bibtex}");
}

#[test]
fn fields_by_name() {
    let lib = library();
    let journal = ["journal", "journaltitle"];
    assert_eq!(
        lib.field("feldmann2017", &journal).as_deref(),
        Some("The Cryosphere")
    );
    assert_eq!(
        lib.field("feldmann2017", &["title"]).as_deref(),
        Some("From cyclic ice streaming to Heinrich-like events"),
        "without its braces"
    );
    assert_eq!(lib.field("feldmann2017", &["issn"]), None);
    assert_eq!(lib.field("nobody", &journal), None);
}

#[test]
fn errors() {
    let missing = Library::load(&[fixture("missing.bib")]);
    assert!(matches!(missing, Err(Error::Read { .. })));
    let broken = Library::load(&[fixture("broken.bib")]).err().unwrap();
    assert!(matches!(broken, Error::Parse { .. }), "{broken}");
    assert!(broken.to_string().contains("broken.bib, line"), "{broken}");
}

#[test]
fn a_bib_that_cannot_be_read_is_left_out_and_the_others_read() {
    let folder = fixture("");
    let bibs = [fixture("missing.bib"), fixture("library.bib"), fixture("broken.bib"), folder.clone()];
    let lib = Library::load_readable(&bibs);
    assert_eq!(lib.len(), library().len());
    assert_eq!(lib.bibs(), [fixture("library.bib")], "a write to one unread is refused");
    let unread: Vec<_> = lib.unread().iter().map(|u| (u.bib.clone(), u.error.clone())).collect();
    assert_eq!(unread[0], (fixture("missing.bib"), "not found".to_string()));
    assert_eq!(unread[1].0, fixture("broken.bib"));
    assert!(unread[1].1.starts_with("line "), "{}", unread[1].1);
    assert_eq!(unread[2], (folder, "a folder, not a .bib file".to_string()));
    assert!(Library::load_readable(&[fixture("library.bib")]).unread().is_empty());
}

#[test]
fn what_cannot_be_read_is_left_out_and_said() {
    // a field the BibTeX parser cannot read (an abstract as Zotero exports it): the entry without it; a key twice:
    // the second entry left out; the rest read
    let lib = Library::load(&[fixture("unreadable.bib")]).unwrap();
    assert_eq!(lib.len(), 2, "{:?}", lib.dropped());
    let kocken = lib.items().iter().find(|i| i.id == "kocken_new_2026a").unwrap();
    assert_eq!(kocken.year, Some(2026));
    let dropped: Vec<String> = lib.dropped().iter().map(|d| d.to_string()).collect();
    assert_eq!(
        dropped,
        [
            "kocken_new_2026a: its abstract left out (unreadable.bib, line 4: unexpected end of file)",
            "robinson2012: left out (unreadable.bib, line 17: duplicate key \"robinson2012\")",
        ],
        "{dropped:?}"
    );
    // a file that does not split into entries is still an error
    assert!(Library::load(&[fixture("broken.bib")]).is_err());
}

/// Reads a real .bib: `PAPERS_BIB=path/to/library.bib cargo test -- --ignored`
#[test]
#[ignore]
fn user_library() {
    let bib = std::env::var("PAPERS_BIB").expect("PAPERS_BIB: the .bib file to read");
    let start = std::time::Instant::now();
    let lib = Library::load(&[PathBuf::from(bib)]).unwrap();
    println!("{} entries in {:?}", lib.len(), start.elapsed());
    assert!(!lib.is_empty());
    for query in [
        "greenland ice sheet",
        "robinson",
        "f:robinson y:2010-2015",
        "10.5194",
    ] {
        let found = lib.search(query, Matching::WordStart, 5);
        println!("{query}: {} matches", found.total);
        for h in found.hits {
            println!(
                "  {} | {} | {}",
                h.item.id,
                marked(&h.title),
                marked(&h.subtitle)
            );
        }
    }
}
