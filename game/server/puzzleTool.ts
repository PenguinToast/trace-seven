import { readFileSync } from 'node:fs'
import pg from 'pg'
import { puzzles } from '../puzzles/index.ts'
import { getPuzzle, importPuzzles, listPuzzles } from './puzzleCatalog.ts'
import { checkPuzzles } from './puzzleValidation.ts'

const [command, arg, ...extra] = process.argv.slice(2)
if (!['check', 'export', 'import'].includes(command) || extra.length || (command === 'import' && !arg))
  throw Error('Usage: puzzleTool.ts check [file.json] | export [id] | import file.json')

const read = (file: string): unknown => JSON.parse(readFileSync(file, 'utf8'))
const ignored = new Set<string>()
if (command === 'check') {
  const checked = checkPuzzles(arg ? read(arg) : puzzles, ignored)
  console.log('Verified ' + checked.length + ' puzzles.')
} else {
  const connectionString = process.env.DATABASE_URL
  if (!connectionString) throw Error('Set DATABASE_URL or run through ./postgres run')
  const db = new pg.Client({ connectionString })
  await db.connect()
  try {
    if (command === 'export') {
      const entries = arg ? [await getPuzzle(db, arg)] : await listPuzzles(db)
      if (arg && !entries[0]) throw Error('Unknown puzzle ' + arg)
      console.log(JSON.stringify(entries, null, 2))
    } else {
      console.log('Published ' + await importPuzzles(db, read(arg), ignored) + ' new puzzles.')
    }
  } finally {
    await db.end()
  }
}
if (ignored.size) console.warn('Ignored unknown puzzle fields', JSON.stringify([...ignored].sort()))
