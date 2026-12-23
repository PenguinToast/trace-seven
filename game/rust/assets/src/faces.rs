//! Local historical SVGs use one Brotli record per printing and a shared
//! image archive. Verify the record, all referenced images and the result.
use crate::{files::open, media};
use base64::{Engine, engine::general_purpose::STANDARD};
use bytes::Bytes;
use regex_lite::Regex;
use serde::Deserialize;
use sha2::{Digest, Sha256};
use std::collections::{HashMap, VecDeque};
use std::io::{self, Read};
use std::path::Path;
use std::sync::{LazyLock, Mutex};

#[derive(Deserialize)]
struct Index {
    version: u32,
    prints: HashMap<String, String>,
    sources: HashMap<String, Option<String>>,
}

type Faces = HashMap<String, (String, Vec<String>)>;

pub struct Archive {
    index: Index,
    last: Option<(String, Faces)>,
    images: VecDeque<(String, String)>,
}

fn invalid() -> io::Error {
    io::Error::other("Invalid archived card face")
}

fn verify(bytes: &[u8], hash: &str) -> io::Result<()> {
    if format!("{:x}", Sha256::digest(bytes)) != hash {
        return Err(invalid());
    }
    Ok(())
}

fn read(path: &Path, hash: &str) -> io::Result<Vec<u8>> {
    let mut bytes = Vec::new();
    let (mut file, _) = open(path)?;
    file.read_to_end(&mut bytes)?;
    verify(&bytes, hash)?;
    Ok(bytes)
}

fn image(index: &Index, root: &Path, hash: &str) -> io::Result<String> {
    static HD: LazyLock<Regex> = LazyLock::new(|| {
        Regex::new(r"^/historical-hd/[0-9]{5}(?:-[0-9]+)?(?:-small)?\.webp$").unwrap()
    });
    if !media::valid_hash(hash) {
        return Err(invalid());
    }
    let path = match index.sources.get(hash).ok_or_else(invalid)? {
        None => root.join(format!("data/faceArchive/images/{hash}.webp")),
        Some(path) if media::printed_hash(path).is_some() || HD.is_match(path) => {
            media::checkout(root, path)
        }
        Some(_) => return Err(invalid()),
    };
    Ok(STANDARD.encode(read(&path, hash)?))
}

pub fn load(
    cache: &Mutex<Option<Archive>>,
    root: &Path,
    path: &str,
    expected: &str,
) -> io::Result<Bytes> {
    static FACE: LazyLock<Regex> = LazyLock::new(|| {
        Regex::new(r"^/historical/(?:hd/)?[a-zA-Z0-9_-]+/([0-9]{5}(?:/[0-9]+)?)\.svg$").unwrap()
    });
    let key = FACE.captures(path).ok_or_else(invalid)?;
    let code = &key[1];
    let dir = root.join("data/faceArchive");
    let mut cache = cache.lock().unwrap();
    let Archive {
        index,
        last,
        images,
    } = match cache.as_mut() {
        Some(archive) => archive,
        None => {
            let (mut file, _) = open(&dir.join("index.json"))?;
            let mut bytes = Vec::new();
            file.read_to_end(&mut bytes)?;
            let index: Index = serde_json::from_slice(&bytes)?;
            if index.version != 1 {
                return Err(invalid());
            }
            cache.insert(Archive {
                index,
                last: None,
                images: VecDeque::new(),
            })
        }
    };
    if last.as_ref().is_none_or(|(id, _)| id != code) {
        let file = dir
            .join("prints")
            .join(format!("{}.br", code.replace('/', "-")));
        let bytes = read(&file, index.prints.get(code).ok_or_else(invalid)?)?;
        let mut json = Vec::new();
        brotli_decompressor::BrotliDecompress(&mut bytes.as_slice(), &mut json)?;
        *last = Some((code.to_owned(), serde_json::from_slice(&json)?));
    }
    let (digest, parts) = last.as_ref().unwrap().1.get(path).ok_or_else(invalid)?;
    if digest != expected {
        return Err(invalid());
    }
    let mut svg = String::new();
    for (i, part) in parts.iter().enumerate() {
        if i % 2 == 0 {
            svg.push_str(part);
        } else if let Some((_, payload)) = images.iter().find(|(hash, _)| hash == part) {
            svg.push_str(payload);
        } else {
            let payload = image(index, root, part)?;
            svg.push_str(&payload);
            if images.len() >= 16 {
                images.pop_front();
            }
            images.push_back((part.clone(), payload));
        }
    }
    drop(cache);
    verify(svg.as_bytes(), expected)?;
    Ok(svg.into())
}
