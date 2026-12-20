import { createHash } from 'node:crypto'
import { readFileSync } from 'node:fs'
import type { Card } from '../catalog.ts'
import captions from '../data/rebootCaptions.json' with { type: 'json' }
import plates from '../data/rebootPlates.json' with { type: 'json' }
import { overprint, xml } from './printFrame.ts'
import { rebootCorpFrame } from './rebootCorpFrame.ts'
import { rebootRunnerFrame } from './rebootRunnerFrame.ts'

// A flipped card in play can have its own design and printing number.
// Its artwork and measurements must match the reverse in the inspector.
type Plate = { plate: string; also?: string }
const flavor: Record<string, Record<string, string>> = captions
for (const code of Object.keys(flavor))
  if (!Object.hasOwn(plates, code)) throw Error('Unknown Reboot caption face: ' + code)
const prints = new Map<string, { canonical: string; hash: string }>()
for (const [code, ref] of Object.entries<Plate>(plates)) {
  const printing = { canonical: code, hash: ref.plate }
  prints.set(code, printing)
  if (ref.also) prints.set(ref.also, printing)
}

let last: { hash: string; content: string } | undefined
function image(hash: string) {
  if (last?.hash !== hash) {
    if (!/^[a-f0-9]{64}$/.test(hash)) throw Error('Invalid Reboot plate digest')
    const bytes = readFileSync(new URL('../data/faceArchive/images/' + hash + '.webp', import.meta.url))
    if (createHash('sha256').update(bytes).digest('hex') !== hash) throw Error('Changed Reboot plate: ' + hash)
    last = { hash, content: bytes.toString('base64') }
  }
  return last.content
}

type Labels = { title: string; type: string; prose: string }

export function rebootFace(c: Card, code: string, locale: string, labels: Labels,
  localizedName: (code: string, card: Card) => string) {
  const source = prints.get(code)
  if (!source) throw Error('Missing Reboot print: ' + code)
  const caption = flavor[source.canonical]
  if (caption && !caption[locale]?.trim()) throw Error('Missing flavor text: ' + locale + ' ' + code)
  const frame = (c.side === 'runner' ? rebootRunnerFrame : rebootCorpFrame)(c, source.canonical)
  const split = frame.subtitle ? labels.title.search(/[:：—]/) : -1
  const name = split < 0 ? labels.title : labels.title.slice(0, split).trim()
  const fields: Parameters<typeof overprint>[0] = [
    ['title', frame.title, (c.unique && c.type !== 'identity' ? '◆ ' : '') + name],
    ['type', frame.type, labels.type],
    ['rules', frame.rules, labels.prose, caption?.[locale]],
  ]
  if (split >= 0 && frame.subtitle) fields.push(['subtitle', frame.subtitle, labels.title.slice(split + 1).trim()])
  if (frame.flip) {
    if (c.faces.length !== 1) throw Error('Missing named reverse: ' + code)
    fields.push(['flip', frame.flip, localizedName(code + '/1', { ...c, ...c.faces[0] })])
  }
  return '<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 300 419" width="750" height="1050" ' +
    'xml:lang="' + locale + '" lang="' + locale + '"><title>' + xml(labels.title) + '</title>' +
    '<image width="300" height="419" preserveAspectRatio="none" href="data:image/webp;base64,' +
    image(source.hash) + '"/>' + overprint(fields) + '</svg>'
}
