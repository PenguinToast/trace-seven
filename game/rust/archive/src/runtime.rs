//! The three namespaces of a playable position. A handle identifies a
//! physical copy or snapshot, while a shared progress record lives in the
//! resolution stack. Neither namespace is the seat-visible card index.
use crate::{Error, Node, pieces::Pieces, resolution::Resolution, timing::Timing};

pub struct Runtime<'a> {
    pub pieces: Pieces<'a>,
    pub resolution: Resolution<'a>,
    pub timing: Timing<'a>,
}

impl<'a> Runtime<'a> {
    /// Called only on an authenticated engine image. The caller checks
    /// the deal and registry against its pinned match metadata separately.
    pub fn load(image: &'a Node) -> Result<Self, Error> {
        if image.get("schema").and_then(Node::as_i64) != Some(2) {
            return Err(Error::Unsupported);
        }
        let resolution = Resolution::load(image)?;
        let planned = image
            .get("root")
            .and_then(|root| root.get("declinedDuringBreak"))
            .is_some();
        resolution
            .validate_owners(planned)
            .map_err(|_| Error::Invalid)?;
        Ok(Self {
            pieces: Pieces::load(image)?,
            resolution,
            timing: Timing::load(image)?,
        })
    }
}
