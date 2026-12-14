//! Search the library: every term of the query must match (or must not, for
//! an excluded term), and the matches come newest first. Or find the entries
//! closest to a reference. Each hit marks the words that matched, to show them.

use std::cmp::Reverse;
use std::collections::{BTreeMap, HashMap};
use std::path::{Path, PathBuf};
use std::sync::{Arc, OnceLock};

use serde::Serialize;

use crate::bib::{self, BibEntry, Dropped, Snapshot};
use crate::fields::field;
use crate::query::{self, Field, Query, Schema, Term};
use crate::record::{Marks, Record, mark};
use crate::reference::Reference;
use crate::table::Identities;
use crate::text::{Matching, Span, fold};
use crate::{Error, Item, Result};

/// What a word of a reference counts for, in the entry most like it.
const FIRST_AUTHOR: f32 = 4.0;
const AUTHOR: f32 = 3.0;
const YEAR: f32 = 2.0;
const TITLE: f32 = 1.0;
const JOURNAL: f32 = 0.5;
/// An entry closest to a reference counts at least this, and half of the best.
const CLOSE: f32 = 3.0;

#[derive(Default)]
pub struct Library {
    items: Vec<Item>,
    records: Vec<Record>,
    /// the items newest first, then by first author and title
    order: Vec<usize>,
    by_id: HashMap<String, usize>,
    /// the entry of each item, as parsed and as written
    entries: Vec<BibEntry>,
    bibs: Vec<PathBuf>,
    /// each .bib file as read, for a write to check it is still the same
    snapshots: HashMap<PathBuf, Snapshot>,
    /// what the files have that could not be read, left out
    dropped: Vec<Dropped>,
    /// the .bib files that could not be read at all, left out
    unread: Vec<Unread>,
    /// the identities of the items, at the first ask
    pub(crate) identities: OnceLock<Arc<Identities>>,
}

/// A .bib file of the library that could not be read, and why, in words: "not found", "line 12: …".
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Unread {
    pub bib: PathBuf,
    pub error: String,
}

/// Why a .bib file could not be read, without its path.
fn reason(error: &Error) -> String {
    match error {
        Error::Read { source, .. } => match source.kind() {
            std::io::ErrorKind::NotFound => "not found".to_string(),
            std::io::ErrorKind::IsADirectory => "a folder, not a .bib file".to_string(),
            std::io::ErrorKind::PermissionDenied => "no permission to read it".to_string(),
            _ => source.to_string(),
        },
        Error::Parse { line, message, .. } => format!("line {line}: {message}"),
        other => other.to_string(),
    }
}

/// The matches of a search, the first `limit` of them with their marks.
#[derive(Debug, Clone, Default, Serialize)]
pub struct Found {
    pub hits: Vec<Hit>,
    pub total: usize,
    /// the matches of each year, but for the year filters of the query:
    /// from the first year to the last, the years without a match included
    pub years: Vec<YearCount>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct YearCount {
    pub year: i32,
    pub count: usize,
    /// whether the year filters of the query take this year
    pub selected: bool,
}

#[derive(Debug, Clone, Serialize)]
pub struct Hit {
    pub item: Item,
    pub title: Vec<Span>,
    pub subtitle: Vec<Span>,
    /// for each author, whether it matched
    pub authors: Vec<bool>,
}

impl Library {
    /// The entries of these .bib files, in order. One that cannot be read is an error.
    pub fn load(bibs: &[PathBuf]) -> Result<Library> {
        let files = bibs
            .iter()
            .map(|bib| Ok((bib.clone(), bib::read(bib)?)))
            .collect::<Result<Vec<_>>>()?;
        Ok(Library::of(files))
    }

    /// The entries of the .bib files that can be read, in order: one that cannot (gone, a folder, a
    /// syntax error) is left out and said (`unread`), and does not take the others with it.
    pub fn load_readable(bibs: &[PathBuf]) -> Library {
        let mut unread = Vec::new();
        // a file whose reading fails (a panic) said unread as well, the others
        // kept
        let files = (bibs.iter())
            .filter_map(|bib| {
                let read = papers_guard::isolated(bib.display(), || bib::read(bib));
                match read {
                    Some(Ok(file)) => Some((bib.clone(), file)),
                    Some(Err(error)) => {
                        unread.push(Unread { bib: bib.clone(), error: reason(&error) });
                        None
                    }
                    None => {
                        let error = "an internal error".to_string();
                        unread.push(Unread { bib: bib.clone(), error });
                        None
                    }
                }
            })
            .collect();
        let mut library = Library::of(files);
        library.unread = unread;
        library
    }

    /// The library of the .bib files read, in their order.
    fn of(files: Vec<(PathBuf, bib::BibFile)>) -> Library {
        let mut entries = Vec::new();
        let mut snapshots = HashMap::new();
        let mut dropped = Vec::new();
        let mut bibs = Vec::new();
        for (bib, file) in files {
            entries.extend(file.entries);
            snapshots.insert(bib.clone(), file.snapshot);
            dropped.extend(file.dropped);
            bibs.push(bib);
        }
        // the key is the id, numbered when several entries have it
        let mut count: HashMap<String, usize> = HashMap::new();
        for e in &entries {
            *count.entry(e.entry.key.clone()).or_default() += 1;
        }
        let mut seen: HashMap<String, usize> = HashMap::new();
        // the item and the record of each entry; an entry whose reading fails
        // (a panic) left out with them, said as one the parser cannot read is
        let (mut items, mut records, mut kept) = (Vec::new(), Vec::new(), Vec::new());
        for e in entries {
            let key = &e.entry.key;
            let n = seen.entry(key.clone()).or_default();
            *n += 1;
            let id = if count[key] > 1 {
                format!("{key}#{n}")
            } else {
                key.clone()
            };
            let what = format!("{key} of {}", e.bib.display());
            let read = papers_guard::isolated(what, || {
                let item = Item::from_entry(&e, id);
                let record = record((&item, &e));
                (item, record)
            });
            match read {
                Some((item, record)) => {
                    items.push(item);
                    records.push(record);
                    kept.push(e);
                }
                None => dropped.push(Dropped {
                    line: e.line,
                    bib: e.bib.clone(),
                    key: key.clone(),
                    field: None,
                    message: "an internal error".to_string(),
                    at: e.span.start,
                }),
            }
        }
        let mut library = Library::new(items, records, kept, bibs, snapshots);
        library.dropped = dropped;
        library
    }

    /// The .bib files that could not be read, left out (`load_readable`).
    pub fn unread(&self) -> &[Unread] {
        &self.unread
    }

    /// What the .bib files have that could not be read, and was left out: a field of an entry (the entry is there
    /// without it), or an entry.
    pub fn dropped(&self) -> &[Dropped] {
        &self.dropped
    }

    fn new(
        items: Vec<Item>,
        records: Vec<Record>,
        entries: Vec<BibEntry>,
        bibs: Vec<PathBuf>,
        snapshots: HashMap<PathBuf, Snapshot>,
    ) -> Library {
        let mut order: Vec<usize> = (0..items.len()).collect();
        order.sort_by_cached_key(|&i| {
            let it = &items[i];
            let first = it.families.first().map(|f| fold(f)).unwrap_or_default();
            (Reverse(it.year), first, fold(&it.title))
        });
        let by_id = items
            .iter()
            .enumerate()
            .map(|(i, it)| (it.id.clone(), i))
            .collect();
        Library {
            items,
            records,
            order,
            by_id,
            entries,
            bibs,
            snapshots,
            dropped: Vec::new(),
            unread: Vec::new(),
            identities: OnceLock::new(),
        }
    }

    /// The .bib files of the library.
    pub fn bibs(&self) -> &[PathBuf] {
        &self.bibs
    }

    pub fn len(&self) -> usize {
        self.items.len()
    }

    pub fn is_empty(&self) -> bool {
        self.items.is_empty()
    }

    /// The items, in the order of the files.
    pub fn items(&self) -> &[Item] {
        &self.items
    }

    pub fn get(&self, id: &str) -> Option<&Item> {
        self.by_id.get(id).map(|&i| &self.items[i])
    }

    /// The item of key `key` in .bib file `bib`, which stays the same when
    /// the ids change with the files of the library.
    pub fn find(&self, bib: &Path, key: &str) -> Option<&Item> {
        self.items.iter().find(|it| it.bib == bib && it.key == key)
    }

    /// An item as a hit without marks: one not found by a search.
    pub fn hit(&self, id: &str) -> Option<Hit> {
        self.by_id
            .get(id)
            .and_then(|&i| self.isolated_hit(i, &Marks::default()))
    }

    /// The BibTeX of an item, formatted.
    pub fn bibtex(&self, id: &str) -> Option<String> {
        let e = self.entry(id)?;
        // one that cannot be formatted (an error, a panic) as it is written:
        // never left out of what is copied or exported
        let formatted = papers_guard::isolated(format_args!("the BibTeX of {id}"), || {
            e.entry.to_bibtex_string().ok()
        });
        Some(formatted.flatten().unwrap_or_else(|| e.raw.clone()))
    }

    /// The BibTeX of items, formatted, one after another: a .bib file of
    /// their own (the strings expanded).
    pub fn export(&self, ids: &[String]) -> String {
        let entries: Vec<String> = ids.iter().filter_map(|id| self.bibtex(id)).collect();
        entries.join("\n\n") + "\n"
    }

    /// The BibTeX of an item as written in its .bib file.
    pub fn raw(&self, id: &str) -> Option<&str> {
        self.entry(id).map(|e| e.raw.as_str())
    }

    /// The text of the first non-empty field of an item among `keys`
    /// (`journal`, `issn`, …): braces and LaTeX commands are gone.
    pub fn field(&self, id: &str, keys: &[&str]) -> Option<String> {
        field(&self.entry(id)?.entry, keys)
    }

    /// The entry of an item, as parsed and as written.
    pub(crate) fn entry(&self, id: &str) -> Option<&BibEntry> {
        self.by_id.get(id).map(|&i| &self.entries[i])
    }

    /// The entries of a .bib file of the library.
    pub(crate) fn entries_in(&self, bib: &Path) -> impl Iterator<Item = &BibEntry> {
        self.entries.iter().filter(move |e| e.bib == bib)
    }

    /// A .bib file of the library as it was read.
    pub(crate) fn snapshot(&self, bib: &Path) -> Option<Snapshot> {
        self.snapshots.get(bib).copied()
    }

    /// The items, newest first.
    pub(crate) fn ordered(&self) -> impl Iterator<Item = &Item> {
        self.order.iter().map(|&i| &self.items[i])
    }

    /// The ids of the items that match a query, newest first: all the items
    /// for an empty query.
    pub fn matching(&self, query: &str, matching: Matching) -> Vec<String> {
        let query = Query::parse(query, Schema::default());
        // an item whose check fails (a panic) left out, the others kept
        self.order
            .iter()
            .filter(|&&i| {
                let what = format_args!("the search of {}", self.items[i].id);
                papers_guard::isolated(what, || self.records[i].check(&query, matching).is_some())
                    .unwrap_or(false)
            })
            .map(|&i| self.items[i].id.clone())
            .collect()
    }

    pub fn search(&self, query: &str, matching: Matching, limit: usize) -> Found {
        let terms = query::parse(query);
        if terms.is_empty() {
            return Found::default();
        }
        // the years are counted before the year filters apply
        let (year_terms, terms): (Vec<&Term>, Vec<&Term>) =
            terms.iter().partition(|t| t.field == Field::Year);
        let mut counts = BTreeMap::new();
        let mut found = Vec::new();
        for &i in &self.order {
            let record = &self.records[i];
            let mut marks = Marks::default();
            // an item whose check fails (a panic) left out, the others kept
            let what = format_args!("the search of {}", self.items[i].id);
            let passes = papers_guard::isolated(what, || {
                let passes = terms.iter().all(|t| record.passes(t, matching, &mut marks));
                let in_years = passes
                    && year_terms
                        .iter()
                        .all(|t| record.passes(t, matching, &mut marks));
                (passes, in_years)
            });
            let Some((passes, in_years)) = passes else {
                continue;
            };
            if !passes {
                continue;
            }
            if let Some(year) = self.items[i].year {
                *counts.entry(year).or_insert(0) += 1;
            }
            if in_years {
                found.push((i, marks));
            }
        }
        let selected = |year| {
            year_terms
                .iter()
                .all(|t| t.patterns.iter().any(|p| p.matches_year(year)) != t.negated)
        };
        let years = match (counts.keys().next(), counts.keys().next_back()) {
            (Some(&first), Some(&last)) => (first..=last)
                .map(|year| YearCount {
                    year,
                    count: counts.get(&year).copied().unwrap_or(0),
                    selected: selected(year),
                })
                .collect(),
            _ => Vec::new(),
        };
        Found {
            total: found.len(),
            hits: found
                .into_iter()
                .take(limit)
                .filter_map(|(i, marks)| self.isolated_hit(i, &marks))
                .collect(),
            years,
        }
    }

    /// The entries closest to a reference, the best first: the entry of its
    /// DOI, else those that have most of its words, names counting most.
    pub fn closest(&self, reference: &str, limit: usize) -> Found {
        let reference = Reference::parse(reference);
        let entry_of_doi = reference.doi.as_ref().and_then(|doi| {
            let mut records = self.records.iter();
            records.position(|r| r.doi == *doi || r.key == *doi)
        });
        let mut close: Vec<(f32, usize, Marks)> = match entry_of_doi {
            Some(i) => vec![(0.0, i, Marks::default())],
            None => self
                .order
                .iter()
                .map(|&i| {
                    let mut marks = Marks::default();
                    // one whose likeness fails (a panic) not close, the
                    // others kept
                    let what = format_args!("the likeness of {}", self.items[i].id);
                    let like = papers_guard::isolated(what, || {
                        likeness(&self.records[i], &reference, &mut marks)
                    });
                    (like.unwrap_or(0.0), i, marks)
                })
                .collect(),
        };
        if entry_of_doi.is_none() {
            // stable: the equally close ones newest first
            close.sort_by(|a, b| b.0.total_cmp(&a.0));
            let best = close.first().map_or(0.0, |c| c.0);
            close.retain(|c| c.0 >= CLOSE && c.0 >= best / 2.0);
        }
        Found {
            total: close.len(),
            hits: close
                .into_iter()
                .take(limit)
                .filter_map(|(_, i, marks)| self.isolated_hit(i, &marks))
                .collect(),
            years: Vec::new(),
        }
    }

    /// `marked_hit`, none if it fails (a panic): that hit left out, the
    /// others kept.
    fn isolated_hit(&self, i: usize, marks: &Marks) -> Option<Hit> {
        let what = format_args!("the hit of {}", self.items[i].id);
        papers_guard::isolated(what, || self.marked_hit(i, marks))
    }

    fn marked_hit(&self, i: usize, marks: &Marks) -> Hit {
        let (item, record) = (&self.items[i], &self.records[i]);
        let authors = (0..item.authors.len()).map(|a| marks.authors.iter().any(|&(x, _)| x == a));
        Hit {
            title: record.title_spans(marks),
            subtitle: item.subtitle_spans(marks),
            authors: authors.collect(),
            item: item.clone(),
        }
    }
}

/// The record of an item, its abstract from its entry, and what it has: the
/// fields of the entry, and "pdf" with a linked file.
fn record((item, entry): (&Item, &BibEntry)) -> Record {
    let pdf = (!item.files.is_empty()).then_some("pdf");
    Record::new(&item.title)
        .authors(&item.families)
        .year(item.year)
        // a preprint's server searched as its journal
        .container(
            item.container
                .as_deref()
                .or(item.server.as_deref())
                .unwrap_or_default(),
        )
        .r#abstract(&field(&entry.entry, &["abstract"]).unwrap_or_default())
        .keywords(&item.keywords)
        .key(&item.key)
        .doi(item.doi.as_deref().unwrap_or_default())
        .has(entry.entry.fields.keys().map(String::as_str).chain(pdf))
}

/// How much a record is like a reference: each word of the reference counts
/// once, for what it is in the record (an author, a word of the title or
/// journal), and so does the year.
fn likeness(record: &Record, reference: &Reference, marks: &mut Marks) -> f32 {
    let matching = Matching::WordStart;
    let mut score = 0.0;
    for w in &reference.words {
        let mut counts: f32 = 0.0;
        for (a, author) in record.authors.iter().enumerate() {
            let words = author.find(w, matching);
            if !words.is_empty() {
                counts = counts.max(if a == 0 { FIRST_AUTHOR } else { AUTHOR });
                marks
                    .authors
                    .extend(words.into_iter().map(|word| (a, word)));
            }
        }
        if mark(&mut marks.title, record.title.find(w, matching)) {
            counts = counts.max(TITLE);
        }
        if mark(&mut marks.container, record.container.find(w, matching)) {
            counts = counts.max(JOURNAL);
        }
        score += counts;
    }
    if record.year.is_some_and(|y| reference.years.contains(&y)) {
        marks.year = true;
        score += YEAR;
    }
    score
}
