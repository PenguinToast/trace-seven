// Runs only explicitly selected, DB-free test suites. The normal reporter
// never executes test modules, even for dynamic registrations.
import { readdirSync } from 'node:fs'
import { spawnSync } from 'node:child_process'
import { files, folder, inventory, isolated as allow, mappedSuites, root } from './inventory.mjs'

const suites = process.argv.slice(2).flatMap(s => s === '--mapped' ? [...mappedSuites()] : [s])
if (!suites.length || !process.allowedNodeEnvironmentFlags.has('--allow-net'))
  throw Error('Use Node 25 with network permissions and specify one or more suites from ' + allow.join(', '))
const selected = new Set()
for (const s of suites) {
  const paths = files.filter(f => f.endsWith('.test.ts') && allow.some(dir =>
    f.startsWith('tests/' + dir + '/') && (s === dir || s === f)))
  if (!paths.length) throw Error('Not an isolated test suite or file: ' + s)
  for (const file of paths) selected.add(file)
}

inventory({ prepare: true, select: () => false })
const sources = [...allow, 'data', 'tests', 'ui', 'puzzles', 'package.json',
  'rust/coverage/observe.mjs', 'rust/target/test-coverage/plans', '../library/art/objects',
  'bench/worlds2026/swiss.json', 'bench/rebootMetadata.ts', '../library/raw/netrunnerdb-cards.json',
  'node_modules/react', 'node_modules/react-dom', 'node_modules/scheduler',
  ...readdirSync(root + 'bench/neural').filter(f => f.endsWith('.ts')).map(f => 'bench/neural/' + f),
  ...readdirSync(root).filter(f => f.endsWith('.ts'))]
const args = ['--permission', ...sources.map(p => '--allow-fs-read=' + root + p),
  '--allow-fs-write=' + folder + 'runs', '--experimental-strip-types',
  '--import', './rust/coverage/observe.mjs']
for (const file of selected) {
  const result = spawnSync(process.execPath, [...args, file], {
    cwd: root, env: {}, encoding: 'utf8', timeout: 180000,
  })
  if (result.status !== 0) {
    console.error(file, result.error || result.stderr || result.stdout.slice(-2000))
    process.exitCode = 1
  } else console.log(file, 'ok')
}
