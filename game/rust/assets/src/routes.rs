use regex_lite::Regex;
use serde::Deserialize;
use std::collections::{HashMap, HashSet};
use std::io;
use std::path::Path;
use std::sync::LazyLock;

#[derive(Clone, Copy, Deserialize, PartialEq, Eq, Debug)]
#[serde(rename_all = "lowercase")]
pub enum Page {
    Home,
    Public,
    Private,
}

#[derive(Deserialize)]
pub struct Browser {
    pub script: String,
    pub style: String,
    pub faces: HashSet<String>,
    pub guides: Vec<(String, String)>,
    pages: HashMap<String, Page>,
    translated: Vec<String>,
}

impl Browser {
    pub fn load() -> Self {
        serde_json::from_str(include_str!("../browser.json"))
            .expect("valid checked-in browser allowlist")
    }

    // parsePath in routes.ts accepts one trailing slash on app routes only.
    pub fn page(&self, path: &str) -> Option<Page> {
        let path = if path.len() > 2 {
            path.strip_suffix('/').unwrap_or(path)
        } else {
            path
        };
        if let Some(page) = self.pages.get(path) {
            return Some(*page);
        }
        match path {
            "/index.html" => return Some(Page::Home),
            "/profile/personalize"
            | "/profile/achievements"
            | "/profile/achievements/heist"
            | "/puzzles/mine" => return Some(Page::Private),
            "/puzzles/community" => return Some(Page::Public),
            _ => (),
        }
        let mut parts = path.strip_prefix('/')?.split('/');
        let (section, id, subpage) = (parts.next()?, parts.next()?, parts.next());
        if parts.next().is_some() || !valid_id(id) {
            return None;
        }
        match (section, id, subpage) {
            ("puzzles", "play", Some(puzzle)) if valid_id(puzzle) => Some(Page::Public),
            ("puzzles", "edit", Some(puzzle)) if valid_id(puzzle) => Some(Page::Private),
            ("multiplayer", _, None | Some("decks"))
            | ("match", _, None | Some("replay"))
            | ("replay", _, None) => Some(Page::Private),
            _ => None,
        }
    }

    pub fn files(&self, root: &Path) -> io::Result<HashMap<String, String>> {
        let mut files: HashMap<_, _> = [
            ("/privacy", "public/privacy.html"),
            ("/guides/guide.css", "public/pages/guide.css"),
            ("/guides/language.js", "public/pages/language.js"),
            ("/manifest.json", "public/manifest.json"),
            ("/rulings.json", "public/rulings.json"),
            ("/trace-seven.webmanifest", "public/site.webmanifest"),
            ("/join-alerts.js", "public/join-alerts.js"),
            ("/game.js", "public/game.js"),
            ("/game.css", "public/game.css"),
        ]
        .map(|(url, path)| (url.to_owned(), path.to_owned()))
        .into();
        for lang in &self.translated {
            files.insert(
                format!("/languages/{lang}.json"),
                format!("data/languages/{lang}.json"),
            );
        }
        for (guide, path) in &self.guides {
            files.insert(path.clone(), format!("public/pages/{guide}.html"));
        }
        // The CDN maps these flat URLs to immutable objects. In a checkout
        // only fixed, allowlisted filenames can be selected by the manifest.
        // Selection checks the digest again before serving any bytes.
        let manifest = root.join("public/manifest.json");
        if manifest.try_exists()? {
            let pins: serde_json::Value = serde_json::from_slice(&std::fs::read(manifest)?)?;
            let mut add = |pin: &serde_json::Value, file: &str| {
                if let Some(hash) = pin.as_str().filter(|h| crate::media::valid_hash(h)) {
                    let ext = file.rsplit_once('.').unwrap().1;
                    files.insert(format!("/static/{hash}.{ext}"), format!("public/{file}"));
                }
            };
            add(&pins["opening"]["catalog"], "catalog.js");
            add(&pins["opening"]["script"], "game.js");
            add(&pins["opening"]["style"], "game.css");
            for lang in &self.translated {
                add(&pins["notes"][lang], &format!("packs/notes-{lang}.json"));
            }
        }
        Ok(files)
    }

    pub fn discovery(&self, path: &str, site: &str) -> Option<String> {
        match path {
            "/robots.txt" => Some(format!("Sitemap: {site}/sitemap.xml\n")),
            "/sitemap.xml" => {
                let mut xml = String::from(
                    "<?xml version=\"1.0\" encoding=\"UTF-8\"?>\n<urlset xmlns=\"http://www.sitemaps.org/schemas/sitemap/0.9\">\n",
                );
                for path in
                    std::iter::once("/").chain(self.guides.iter().map(|(_, path)| path.as_str()))
                {
                    xml.push_str(&format!("  <url><loc>{site}{path}</loc></url>\n"));
                }
                xml.push_str("</urlset>\n");
                Some(xml)
            }
            _ => None,
        }
    }
}

fn valid_id(value: &str) -> bool {
    (1..=80).contains(&value.len())
        && value
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || b == b'_' || b == b'-')
}

pub struct Bundle<'a> {
    pub file: String,
    pub hash: &'a str,
    module: bool,
}

impl<'a> Bundle<'a> {
    pub fn parse(path: &'a str) -> Option<Self> {
        static PACK: LazyLock<Regex> = LazyLock::new(|| {
            Regex::new(r"^(?:locale|art|historical|rules|rulings)-[a-z]{2}(?:-Han[st])?$").unwrap()
        });
        let (dir, name) = path.rsplit_once('/')?;
        let (hash, ext) = name.rsplit_once('.')?;
        if !crate::media::valid_hash(hash) {
            return None;
        }
        let file = match (dir, ext) {
            ("/modules/pages" | "/modules/ai" | "/modules/importReplay", "js") => {
                format!("public/packs/{}.js", dir.strip_prefix("/modules/")?)
            }
            (_, "json") => {
                let key = dir.strip_prefix("/packs/")?;
                if !PACK.is_match(key) {
                    return None;
                }
                format!("public/packs/{key}.json")
            }
            _ => return None,
        };
        Some(Self {
            file,
            hash,
            module: dir.starts_with("/modules/"),
        })
    }

    pub fn accepts_query(&self, query: &str) -> bool {
        self.module
            && query.strip_prefix("retry=").is_some_and(|n| {
                (1..=6).contains(&n.len())
                    && !n.starts_with('0')
                    && n.bytes().all(|b| b.is_ascii_digit())
            })
    }
}
