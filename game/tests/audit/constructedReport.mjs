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

export function report(mode, result) {
  const ids = new Set()
  const lines = [header]
  for (const [key, { status, file, name }] of Object.entries(result)) {
    if (status !== 'asserted' || !name || !file) throw Error('Missing gameplay evidence for ' + key)
    const [id, rule] = key.split('/')
    const text = ids.has(id) ? '-' : createHash('sha256').update(cards[id].text).digest('hex')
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
