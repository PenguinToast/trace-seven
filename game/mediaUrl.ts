// The browser build supplies byte-versioned URLs for named media. Server-side
// card definitions and tooling use the same logical paths as the catalog.
declare const MEDIA_URLS: Readonly<Record<string, string>>

export function mediaUrl(path: string) {
  return typeof MEDIA_URLS === 'undefined' ? path : MEDIA_URLS[path] ?? path
}
