// Rust and the browser must trust exactly the same opening script and style.
// Emit these pins from the source, never from the HTML a server is about to serve.
import { createHash } from 'node:crypto'
import { readFileSync, writeFileSync } from 'node:fs'
import { pathToFileURL } from 'node:url'
import { openingScript, openingStyle } from '../openingShell.ts'
import { guidePaths, pagePath, type Menu } from '../routes.ts'
import { translated } from '../ui/i18n/messages.ts'
import { heistArtPaths } from '../heist/overdrive.ts'

const pin = (value: string) => createHash('sha256').update(value).digest('base64')
const menus: Record<Menu, 'home' | 'public' | 'private'> = {
  home: 'home', camp: 'public', practice: 'public', safehouse: 'public', heist: 'public',
  puzzles: 'public', lobby: 'public', deck: 'public', archive: 'private', profile: 'private', admin: 'private',
}
const pages = Object.fromEntries((Object.keys(menus) as Menu[]).map(page => [pagePath({ page }), menus[page]]))
const file = new URL('./assets/browser.json', import.meta.url)
const source = JSON.stringify({
  script: pin(openingScript), style: pin(openingStyle), pages,
  guides: Object.entries(guidePaths), translated, faces: [...heistArtPaths],
}, null, 2) + '\n'

// The compiler consumes a reviewed input. A browser build must never silently
// grant trust to new inline bytes by overwriting it.
export function verifyBrowser() {
  if (readFileSync(file, 'utf8').replaceAll('\r\n', '\n') !== source)
    throw Error('Stale Rust browser allowlist. Run node --experimental-strip-types rust/asset-config.ts --write and review the changes.')
}

if (process.argv[1] && import.meta.url === pathToFileURL(process.argv[1]).href) {
  if (process.argv[2] === '--check') verifyBrowser()
  else if (process.argv[2] === '--write') writeFileSync(file, source)
  else throw Error('Expected --check or --write')
}
