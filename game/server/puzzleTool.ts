import { readFileSync } from 'node:fs'
import pg from 'pg'
import { getPuzzle, importPuzzle } from './puzzleCatalog.ts'
import { checkPuzzle } from './puzzleValidation.ts'

const [command, arg, ...extra] = process.argv.slice(2)
if (!['check', 'export', 'import'].includes(command) || extra.length || (command !== 'check' && !arg))
  throw Error('Usage: puzzleTool.ts check [file.json] | export id | import file.json')

const read = (file: string): unknown => JSON.parse(readFileSync(file, 'utf8'))
const ignored = new Set<string>()
if (command === 'check') {
  if (arg !== undefined) {
    const puzzle = checkPuzzle(read(arg), ignored)
    console.log('Verified ' + puzzle.id + '.')
  } else {
    const { puzzles } = await import('../puzzles/index.ts')
    const ids = new Set<string>()
    for (const entry of puzzles) {
      const { id } = checkPuzzle(entry, ignored)
      if (ids.has(id)) throw Error('Duplicate puzzle ID ' + id)
      ids.add(id)
    }
    if (!ids.size) throw Error('Empty puzzle catalog')
    console.log('Verified ' + ids.size + ' puzzles.')
  }
} else {
  const connectionString = process.env.DATABASE_URL
  if (!connectionString) throw Error('Set DATABASE_URL or run through ./postgres run')
  const db = new pg.Client({ connectionString })
  await db.connect()
  try {
    if (command === 'export') {
      const puzzle = await getPuzzle(db, arg)
      if (!puzzle) throw Error('Unknown puzzle ' + arg)
      console.log(JSON.stringify(puzzle, null, 2))
    } else {
      const added = await importPuzzle(db, read(arg), ignored)
      console.log(added ? 'Published puzzle.' : 'Puzzle already published.')
    }
  } finally {
    await db.end()
  }
}
if (ignored.size) console.warn('Ignored unknown puzzle fields', JSON.stringify([...ignored].sort()))
