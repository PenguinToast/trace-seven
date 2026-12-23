//! Only an allowlisted logical path or a SHA-256 key from the build can
//! select bytes. The release server needs only its read-only redirect index.
use crate::faces::Archive;
use rusqlite::{Connection, OpenFlags, OptionalExtension};
use serde::Deserialize;
use std::borrow::Cow;
use std::collections::HashMap;
use std::io;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};

pub fn valid_hash(value: &str) -> bool {
    value.len() == 64
        && value
            .bytes()
            .all(|b| b.is_ascii_digit() || matches!(b, b'a'..=b'f'))
}

fn named(path: &str) -> bool {
    let Some((name, ext)) = path.strip_prefix('/').and_then(|p| p.rsplit_once('.')) else {
        return false;
    };
    matches!(
        ext,
        "jpg" | "webp" | "png" | "ico" | "svg" | "mp3" | "ttf" | "txt"
    ) && name.split('/').all(|part| {
        !part.is_empty()
            && part
                .bytes()
                .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'_' | b'-'))
    })
}

pub fn printed_hash(path: &str) -> Option<&str> {
    let (prefix, name) = path.strip_prefix("/art/objects/")?.split_once('/')?;
    let (hash, ext) = name.rsplit_once('.')?;
    (prefix.len() == 2
        && hash.starts_with(prefix)
        && valid_hash(hash)
        && matches!(ext, "jpg" | "png" | "webp"))
    .then_some(hash)
}

pub fn checkout(root: &Path, logical: &str) -> PathBuf {
    if logical.starts_with("/art/") {
        root.parent().unwrap().join("library").join(&logical[1..])
    } else {
        root.join("public").join(&logical[1..])
    }
}

fn object(path: &str, hash: &str) -> String {
    format!("{hash}.{}", path.rsplit_once('.').unwrap().1)
}

#[derive(Deserialize)]
struct Entry<'a> {
    // Manifest paths are usually plain ASCII. Borrow until the shared path
    // and reverse lookup are allocated, accepting escaped JSON as well.
    #[serde(borrow)]
    path: Cow<'a, str>,
    #[serde(borrow)]
    sha256: Cow<'a, str>,
    size: u64,
}

#[derive(Deserialize)]
struct Manifest<'a> {
    version: u32,
    #[serde(borrow)]
    assets: Vec<Entry<'a>>,
}

pub struct Catalog {
    names: HashMap<Arc<str>, Box<str>>,
    objects: HashMap<String, Arc<str>>,
    archive: Option<Mutex<Option<Archive>>>,
}

impl Catalog {
    fn load(root: &Path, local: bool) -> io::Result<Self> {
        let raw = std::fs::read(root.join("media-manifest.json"))?;
        let manifest: Manifest = serde_json::from_slice(&raw)?;
        if manifest.version != 1 || manifest.assets.is_empty() {
            return Err(io::Error::other("Invalid media manifest"));
        }
        let mut names = HashMap::with_capacity(manifest.assets.len());
        let mut objects = HashMap::with_capacity(manifest.assets.len());
        let mut previous: Arc<str> = "".into();
        for Entry { path, sha256, size } in manifest.assets {
            if !named(&path)
                || path.as_ref() <= previous.as_ref()
                || !valid_hash(&sha256)
                || !(1..=9_007_199_254_740_991).contains(&size)
                || path.starts_with("/art/") && printed_hash(&path) != Some(&sha256)
            {
                return Err(io::Error::other("Invalid media manifest entry"));
            }
            let ext = path.rsplit_once('.').unwrap().1;
            let key = format!("/static/{sha256}.{ext}");
            previous = path.into();
            objects.insert(key, previous.clone());
            names.insert(previous.clone(), sha256.into());
        }
        Ok(Self {
            names,
            objects,
            archive: local.then(|| Mutex::new(None)),
        })
    }
}

pub enum Media {
    Files(Catalog),
    Redirects(Mutex<Connection>),
}

pub enum Source<'a> {
    File(PathBuf),
    Face(&'a Mutex<Option<Archive>>),
}

pub struct Asset<'a> {
    pub logical: &'a str,
    pub hash: &'a str,
    pub canonical: bool,
    pub source: Source<'a>,
}

impl Media {
    pub fn load(root: &Path, mode: &str) -> io::Result<Self> {
        match mode {
            "local" | "packed" => Ok(Self::Files(Catalog::load(root, mode == "local")?)),
            "r2" => {
                let db = Connection::open_with_flags(
                    root.join("media-redirects.sqlite"),
                    OpenFlags::SQLITE_OPEN_READ_ONLY,
                )
                .map_err(io::Error::other)?;
                db.execute_batch("PRAGMA cache_size = -256")
                    .map_err(io::Error::other)?;
                db.prepare("SELECT digest FROM redirects WHERE path = ?")
                    .map_err(io::Error::other)?;
                Ok(Self::Redirects(Mutex::new(db)))
            }
            _ => Err(io::Error::other("Unknown media mode")),
        }
    }

    // Called before rate limiting. Never consult disk here.
    pub fn contains(&self, path: &str) -> bool {
        match self {
            Self::Files(catalog) => {
                catalog.names.contains_key(path) || catalog.objects.contains_key(path)
            }
            Self::Redirects(_) => named(path),
        }
    }

    pub fn redirect(&self, path: &str) -> io::Result<Option<String>> {
        let Self::Redirects(db) = self else {
            return Ok(None);
        };
        if !named(path) {
            return Ok(None);
        }
        let db = db.lock().unwrap();
        let mut stmt = db
            .prepare_cached("SELECT lower(hex(digest)) FROM redirects WHERE path = ?")
            .map_err(io::Error::other)?;
        let hash: Option<String> = stmt
            .query_row([path], |row| row.get(0))
            .optional()
            .map_err(io::Error::other)?;
        match hash {
            Some(hash) if valid_hash(&hash) => Ok(Some(format!("/static/{}", object(path, &hash)))),
            Some(_) => Err(io::Error::other("Invalid media redirect")),
            None => Ok(None),
        }
    }

    pub fn get<'a>(&'a self, root: &Path, path: &str) -> Option<Asset<'a>> {
        let Self::Files(catalog) = self else {
            return None;
        };
        let canonical = catalog.objects.get(path);
        let (logical, hash) = catalog
            .names
            .get_key_value(canonical.map_or(path, |name| name.as_ref()))?;
        let source = match &catalog.archive {
            Some(cache) if logical.starts_with("/historical/") => Source::Face(cache),
            Some(_) => Source::File(checkout(root, logical)),
            None => Source::File(root.join("media-objects").join(object(logical, hash))),
        };
        Some(Asset {
            logical,
            hash,
            canonical: canonical.is_some(),
            source,
        })
    }
}
