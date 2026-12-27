/** Read the two published checkpoint schemas without starting a simulator. */
import { createHash } from 'node:crypto'
import { readFileSync } from 'node:fs'
import { cards } from '../../catalog.ts'
import { dimensions as first } from './encode.ts'
import { dimensions as second } from './encode2.ts'

const cardIds = Object.keys(cards).sort()
function schema(version = 1) {
  if (![1, 2].includes(version)) throw Error('Unknown neural schema')
  const dimensions = version === 2 ? second : first
  const hash = createHash('sha256')
  for (const name of version === 2 ? ['encode.ts', 'encode2.ts'] : ['encode.ts'])
    hash.update(readFileSync(new URL(name, import.meta.url), 'utf8').replaceAll('\r\n', '\n'))
  return { version, dimensions, cardIds, encoder: hash.digest('hex') }
}

console.log(JSON.stringify(schema(Number(process.argv[2]))))
