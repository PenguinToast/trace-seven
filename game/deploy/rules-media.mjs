import { createHash } from 'node:crypto'
import { readFile } from 'node:fs/promises'

// Keep the upstream offline reference self-contained on disk. The online
// document shares each symbol across repeated occurrences and releases.
export async function rulesMedia() {
  const source = await readFile(new URL('../../library/rules/offline.html', import.meta.url), 'utf8')
  const symbols = new Map()
  const html = source.replace(/src="data:image\/svg\+xml;base64,([a-zA-Z0-9+/=]+)"/g, (_, encoded) => {
    const bytes = Buffer.from(encoded, 'base64')
    if (!bytes.length || bytes.toString('base64') !== encoded) throw Error('Malformed inline rules symbol')
    const sha = createHash('sha256').update(bytes).digest('hex')
    symbols.set('/rules-symbols/' + sha + '.svg', bytes)
    return 'src="/static/' + sha + '.svg"'
  })
  if (/data:(?:image|audio|video|font)\//i.test(html)) throw Error('Unpublished embedded media in the online rules')
  return { html, symbols }
}
