// Keep this file out of the production bundle. Its inputs are the current
// catalog and the live gameplay suites loaded by constructed.mjs.
import { readFileSync, writeFileSync } from 'node:fs'
import { createHash } from 'node:crypto'
import { cards } from '../../catalog.ts'

const file = 'bench/constructed-outcomes.tsv'
const header = 'Design\tRule\tSuite\tTest\tText SHA-256 (first row)'
export function readReport() {
  const [first, ...lines] = readFileSync(file, 'utf8').trimEnd().split('\n')
  if (first !== header) throw Error('Invalid report header')
  return new Map(
    lines.map(line => {
      const [id, rule, file, name] = line.split('\t')
      return [id + '/' + rule, { file, name }]
    }),
  )
}

// The printed map is edited independently of the engine inventory. New
// text lines and alternate faces cannot disappear in a regenerated report.
function verifyPrinted(result) {
  const [header, ...rows] = readFileSync('bench/printed-rules.tsv', 'utf8').trimEnd().split('\n')
  if (header !== 'Design\tFace\tParagraph\tRules') throw Error('Invalid printed rule map')
  const missing = new Set()
  for (const card of Object.values(cards)) {
    if (!card.formats.includes('unlimited')) continue
    for (const [face, print] of [card, ...card.faces].entries()) {
      const lines = print.text.split('\n').filter(line => line.trim())
      if (!lines.length) missing.add([card.id, face, 'base'].join('/'))
      lines.forEach((_, index) => missing.add([card.id, face, index + 1].join('/')))
    }
  }
  const unused = new Set(Object.keys(result))
  for (const row of rows) {
    const [id, face, line, rules, extra] = row.split('\t')
    if (!rules || extra !== undefined || !missing.delete([id, face, line].join('/')))
      throw Error('Invalid or duplicate paragraph: ' + row)
    for (const name of rules.split(',')) {
      const key = id + '/' + name
      if (!Object.hasOwn(result, key)) throw Error('No tested rule for ' + key + ' at ' + face + '/' + line)
      unused.delete(key)
    }
  }
  if (missing.size) throw Error('Unreviewed paragraphs: ' + [...missing].join(', '))
  if (unused.size) throw Error('Rules with no printed reference: ' + [...unused].join(', '))
  console.error(rows.length, 'printed paragraphs and base entries checked')
}

function digest(card) {
  const text = [card, ...card.faces].map(face => face.text).join('\0')
  return createHash('sha256').update(text).digest('hex')
}

export function report(mode, result) {
  verifyPrinted(result)
  const ids = new Set()
  const lines = [header]
  for (const [key, { status, file, name }] of Object.entries(result)) {
    if (status !== 'asserted' || !name || !file) throw Error('Missing gameplay evidence for ' + key)
    const [id, rule] = key.split('/')
    const text = ids.has(id) ? '-' : digest(cards[id])
    const fields = [id, rule, file, name, text]
    if (fields.some(f => /[\t\n\r]/.test(f))) throw Error('Invalid TSV cell for ' + key)
    lines.push(fields.join('\t'))
    ids.add(id)
  }
  const missing = Object.values(cards).filter(c => c.formats.includes('unlimited') && !ids.has(c.id))
  if (missing.length) throw Error('No gameplay outcome for ' + missing.map(c => c.id).join(', '))
  const output = lines.join('\n') + '\n'
  if (mode === '--check' && output !== readFileSync(file, 'utf8'))
    throw Error('Rules text, inventory or gameplay witnesses changed. Review the differences with --write.')
  if (mode === '--write') writeFileSync(file, output)
  console.error(ids.size, 'constructed designs with verified outcomes')
}
