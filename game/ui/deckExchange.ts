import { canonicalSpelling } from './cards/names.ts'
import { joinMessages, msg } from '../engine/messages.ts'
import { MessageError } from '../engine/messageError.ts'
import { cards, formatSpec, type Deck } from '../catalog.ts'
import { parseNetrunnerDBDeck } from './deckPrintings.ts'
import { parseList, retekiSpelling } from './deckText.ts'
import type { LocalizeCard } from './workshop/search.ts'

const deckId = /^(?:[1-9]\d{0,9}|[\da-f]{8}-(?:[\da-f]{4}-){3}[\da-f]{12})$/i
const publicApi = 'https://netrunnerdb.com/api/2.0/public/'
const retekiOrigin = 'https://nrdb.reteki.fun/'
const retekiLists = retekiOrigin + 'api/2.0/public/decklist/'
const unavailableList = 'No deck found. Check that it’s public or paste the decklist as text.'
const wrongLink = 'Use a NetrunnerDB decklist or shared deck link, or paste the list itself.'

export function isRetekiEndpoint(endpoint: string): boolean {
  return endpoint.startsWith(retekiLists) && /^[1-9]\d{0,9}$/.test(endpoint.slice(retekiLists.length))
}

// Rebuild a public endpoint from the route and ID alone. Never fetch a pasted
// URL directly or forward its hostname, query, private tokens or fragment.
export function deckEndpoint(input: string): string | undefined {
  const text = input.trim()
  if (deckId.test(text)) return publicApi + 'decklist/' + text.toLowerCase()
  if (/[\r\n]/.test(text) || !/^(?:\w+:\/\/|(?:www\.)?netrunnerdb\.com\/)/i.test(text)) return
  if (text.toLowerCase().startsWith(retekiOrigin)) {
    // Match the literal route before URL normalization can fold dot segments.
    const path = text.slice(retekiOrigin.length).split(/[?#]/, 1)[0].replace(/\/$/, '')
    const published = path.match(/^(?:[a-z]{2}\/)?decklist\/([1-9]\d{0,9})(?:\/[a-zA-Z\d_-]+)?$/)
    if (published) return retekiLists + published[1]
    if (isRetekiEndpoint(retekiOrigin + path)) return retekiOrigin + path
    throw Error(unavailableList)
  }
  let url: URL
  try { url = new URL(text.includes('://') ? text : 'https://' + text) }
  catch { throw Error(wrongLink) }
  if (!['https:', 'http:'].includes(url.protocol) || !['netrunnerdb.com', 'www.netrunnerdb.com'].includes(url.hostname)
    || url.port || url.username || url.password) throw Error(wrongLink)
  const path = url.pathname.toLowerCase().replace(/^\/[a-z]{2}\//, '/').replace(/\/$/, '')
  const published = path.match(/^\/decklist\/([^/]+)(?:\/[^/]+)?$/)
  const shared = path.match(/^\/deck\/(?:view|edit)\/([^/]+)$/)
  const api = path.match(/^\/api\/2\.0\/public\/(decklist|deck)\/([^/]+)$/)
  const id = published?.[1] ?? shared?.[1] ?? api?.[2]
  if (!id || !deckId.test(id)) throw Error(wrongLink)
  return publicApi + (shared || api?.[1] === 'deck' ? 'deck/' : 'decklist/') + id
}

export async function fetchDeck(endpoint: string, format: string, signal: AbortSignal, localize?: LocalizeCard): Promise<Deck> {
  if (deckEndpoint(endpoint) !== endpoint) throw Error(wrongLink)
  const reteki = isRetekiEndpoint(endpoint)
  const fallback = msg('On NetrunnerDB, export the deck as plain text and paste it here.')
  let response: Response
  let data: unknown
  try {
    response = await fetch(endpoint, { credentials: 'omit', redirect: 'error', referrerPolicy: 'no-referrer', signal })
    if (response.ok) data = await response.json()
  } catch {
    if (reteki) throw Error(unavailableList)
    throw new MessageError(joinMessages([msg('Couldn’t reach NetrunnerDB. Try again or use a file.'), fallback], ' '))
  }
  if (!response.ok && reteki) throw Error(unavailableList)
  if ([401, 403, 404].includes(response.status))
    throw new MessageError(joinMessages([msg('Deck unavailable. Check the link or sharing settings.'), fallback], ' '))
  if (!response.ok) throw new MessageError(joinMessages([msg('NetrunnerDB is unavailable. Try again later.'), fallback], ' '))
  return parseNetrunnerDBDeck(data, format, localize, reteki ? 'reteki' : 'netrunnerdb')
}

// NetrunnerDB’s OCTGN files use printing IDs, even for cards whose names
// contain punctuation its plain text file importer cannot read.
const gameId = '0f38e453-26df-4c04-9d67-6d43de939c77'
const cardPrefix = 'bc0f047c-01b1-427f-a439-d451eda'

export function exportOctgn(deck: Deck) {
  const reboot = formatSpec(deck.format)?.pool.family === 'reboot'
  function row(id: string, qty: number) {
    const { code } = cards[id]
    const title = reboot ? retekiSpelling(id) : canonicalSpelling(cards[id])
    const escaped = title.replaceAll('&', '&amp;').replaceAll('<', '&lt;').replaceAll('>', '&gt;')
    return '    <card qty="' + qty + '" id="' + cardPrefix + code + '">' + escaped + '</card>'
  }
  return [
    '<?xml version="1.0" encoding="utf-8" standalone="yes"?>',
    '<deck game="' + gameId + '">',
    '  <section name="Identity">', row(deck.identity, 1), '  </section>',
    '  <section name="R&amp;D / Stack">',
    ...Object.entries(deck.cards).map(([id, qty]) => row(id, qty)),
    '  </section>', '</deck>',
  ].join('\n')
}

function readOctgn(xml: string, name: string, format: string, localize?: LocalizeCard) {
  const invalid = 'Choose a NetrunnerDB OCTGN (.o8d) deck or its plain text export.'
  if (/<!DOCTYPE/i.test(xml)) throw Error(invalid)
  const doc = new DOMParser().parseFromString(xml, 'application/xml')
  if (doc.querySelector('parsererror') || doc.documentElement.localName !== 'deck' ||
    doc.documentElement.getAttribute('game') !== gameId) throw Error(invalid)
  const counts: Record<string, number> = {}
  for (const node of doc.querySelectorAll('deck > section > card')) {
    const id = node.getAttribute('id') ?? ''
    const code = id.slice(cardPrefix.length)
    const qty = node.getAttribute('qty') ?? ''
    if (!id.startsWith(cardPrefix) || !/^\d{5}$/.test(code) || !/^[1-9]\d?$/.test(qty)) throw Error(invalid)
    counts[code] = (counts[code] ?? 0) + Number(qty)
  }
  return parseNetrunnerDBDeck({ name, cards: counts }, format, localize)
}

export function readDeck(text: string, format: string, filename = '', localize?: LocalizeCard): Deck {
  const body = text.trim()
  if (body.startsWith('<')) return readOctgn(body, filename.replace(/\.o8d$/i, ''), format, localize)
  if (body.startsWith('{')) {
    let data: unknown
    try { data = JSON.parse(body) }
    catch { throw Error('This isn’t valid JSON. Try exporting the deck as plain text.') }
    return parseNetrunnerDBDeck(data, format, localize)
  }
  return parseList(body, format, filename.replace(/\.(txt|md)$/i, ''), localize)
}
