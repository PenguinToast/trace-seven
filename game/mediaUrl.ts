// The browser build supplies byte-versioned URLs for named media. Server-side
// card definitions and tooling use the same logical paths as the catalog.
declare const MEDIA_URLS: Readonly<Record<string, string>>

// Printed originals already carry a content hash. Keep the large catalog
// out of the named URL map and derive the public object path directly.
export function originalArtUrl(hash: string) {
  return typeof MEDIA_URLS === 'undefined'
    ? `/art/objects/${hash.slice(0, 2)}/${hash}.webp`
    : `/static/${hash}.webp`
}

export function mediaUrl(path: string) {
  return typeof MEDIA_URLS === 'undefined' ? path : MEDIA_URLS[path] ?? path
}
