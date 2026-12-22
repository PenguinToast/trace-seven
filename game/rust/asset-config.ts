// Rust and the browser must trust exactly the same opening script and style.
// Emit these pins from the source, never from the HTML a server is about to serve.
import { createHash } from 'node:crypto'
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
process.stdout.write(JSON.stringify({
  script: pin(openingScript), style: pin(openingStyle), pages,
  guides: Object.entries(guidePaths), translated, faces: [...heistArtPaths],
}))
