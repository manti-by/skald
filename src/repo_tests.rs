//! Repository-level checks for the MNT-347 acceptance criteria: the wiki page
//! and its index, the relative-link check from `wiki/AGENTS.md`, and the
//! user-facing documentation in `wiki/docs/MORE.md`.

use std::fs;
use std::path::{Path, PathBuf};
use walkdir::WalkDir;

fn repo_root() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
}

fn wiki_pages(wiki: &Path) -> Vec<PathBuf> {
    let mut pages: Vec<_> = fs::read_dir(wiki.join("pages"))
        .unwrap()
        .filter_map(|entry| entry.ok().map(|entry| entry.path()))
        .filter(|path| path.extension().and_then(|value| value.to_str()) == Some("md"))
        .collect();
    pages.sort();
    pages
}

fn page_name(path: &Path) -> String {
    path.file_name().unwrap().to_string_lossy().to_string()
}

fn markdown_links(text: &str) -> Vec<String> {
    let mut links = Vec::new();
    let mut rest = text;
    while let Some(start) = rest.find("](") {
        let after = &rest[start + 2..];
        let Some(end) = after.find(')') else {
            break;
        };
        links.push(after[..end].to_string());
        rest = &after[end + 1..];
    }
    links
}

#[test]
fn wiki_has_an_indexed_page_for_the_metadata_editor() {
    let wiki = repo_root().join("wiki");
    let pages = wiki_pages(&wiki);
    let mut found = None;
    for page in &pages {
        let text = fs::read_to_string(page).unwrap();
        let has_ticket = text.lines().any(|line| {
            let line = line.trim();
            line.strip_prefix("Ticket:")
                .is_some_and(|value| value.split_whitespace().any(|token| token == "MNT-347"))
        });
        if has_ticket {
            found = Some((page_name(page), text));
            break;
        }
    }
    let (name, text) = found.expect("a wiki page carrying `Ticket: MNT-347`");
    let lower = text.to_lowercase();
    assert!(
        lower.contains("metadata"),
        "the MNT-347 page must mention the metadata editor"
    );
    assert!(lower.contains("editor") || lower.contains("edit"));

    let index = fs::read_to_string(wiki.join("INDEX.md")).unwrap();
    for page in &pages {
        let name = page_name(page);
        assert!(
            index.contains(name.as_str()),
            "wiki page {name} is missing from wiki/INDEX.md"
        );
    }
    let pages_section = index
        .split_once("## Pages")
        .and_then(|(_, rest)| rest.split_once("## By topic"))
        .map(|(pages, _)| pages)
        .expect("wiki/INDEX.md has both a `## Pages` and a `## By topic` section");
    assert!(
        pages_section.contains(name.as_str()),
        "the MNT-347 page is not listed under `## Pages`"
    );
    let topic_section = index
        .split_once("## By topic")
        .map(|(_, section)| section)
        .expect("wiki/INDEX.md has a `## By topic` section");
    assert!(
        topic_section.contains(name.as_str()),
        "the MNT-347 page is not listed under a topic cluster"
    );
}

#[test]
fn every_relative_wiki_link_resolves_and_every_page_is_indexed() {
    let wiki = repo_root().join("wiki");
    let mut checked = 0usize;
    for entry in WalkDir::new(&wiki)
        .into_iter()
        .filter_map(Result::ok)
        .filter(|entry| entry.file_type().is_file())
    {
        let path = entry.path();
        if path.extension().and_then(|value| value.to_str()) != Some("md") {
            continue;
        }
        checked += 1;
        let text = fs::read_to_string(path).unwrap();
        for url in markdown_links(&text) {
            if url.starts_with("http") || url.starts_with('#') {
                continue;
            }
            let target = url.split('#').next().unwrap_or("");
            if target.is_empty() {
                continue;
            }
            let target_path = path.parent().unwrap().join(target);
            assert!(
                target_path.exists(),
                "broken relative link {url:?} in {}",
                path.display()
            );
        }
    }
    assert!(checked > 0, "no wiki markdown files found");

    let index = fs::read_to_string(wiki.join("INDEX.md")).unwrap();
    for page in wiki_pages(&wiki) {
        let name = page_name(&page);
        assert!(index.contains(name.as_str()), "unindexed wiki page {name}");
    }
}

#[test]
fn user_visible_metadata_editing_is_documented_once() {
    let root = repo_root();
    let more = fs::read_to_string(root.join("wiki/docs/MORE.md")).unwrap();
    let lower = more.to_lowercase();
    assert!(
        lower.contains("metadata"),
        "MORE.md must document the metadata editor"
    );
    assert!(
        lower.contains("right-click") || lower.contains("right click"),
        "MORE.md must document the right-click row menu"
    );
    for field in [
        "artist", "title", "album", "year", "track", "comment", "genre",
    ] {
        assert!(
            lower.contains(field),
            "MORE.md must document the editable {field} field"
        );
    }
    assert!(
        lower.contains("cover"),
        "MORE.md must document the cover actions"
    );
    for action in ["add", "replace", "delete"] {
        assert!(
            lower.contains(action),
            "MORE.md must document the cover {action} action"
        );
    }

    let readme = fs::read_to_string(root.join("README.md")).unwrap();
    let readme_lower = readme.to_lowercase();
    assert!(
        !readme_lower.contains("metadata editor") && !readme_lower.contains("edit metadata"),
        "README.md must not restate the metadata editor docs owned by MORE.md"
    );
    assert!(
        !readme_lower.contains("right-click"),
        "README.md must not restate the right-click metadata menu"
    );
}
