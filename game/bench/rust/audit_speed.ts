/** Recheck complete TS audit receipts. Warm both projections, then alternate
 * which goes first on every deal and invert that order on the next repeat.
 * bun bench/rust/audit_speed.ts --workers 4 --repeat 2 --warmup 6 DIR/0000.json DIR/0001.json
 * --games 144 --stride 19 selects (19 * i) % schedule length with disjoint warmups.
 * --control registrations isolates only the sole Continue optimization.
 * Default reference uses the uncached policy observations and full projection.
 */
import { execFile } from 'node:child_process'
import { createHash } from 'node:crypto'
import { readFileSync } from 'node:fs'
import { fileURLToPath } from 'node:url'
import { parseArgs, promisify } from 'node:util'
import { auditor, type Workload } from './audit.ts'

const run = promisify(execFile)
const { values, positionals } = parseArgs({ allowPositionals: true, options: {
  workers: { type: 'string', default: '1' }, warmup: { type: 'string', default: '6' },
  repeat: { type: 'string', default: '2' }, rank: { type: 'string' },
  games: { type: 'string' }, stride: { type: 'string', default: '1' },
  control: { type: 'string', default: 'reference' },
} })
const workers = Number(values.workers), repeat = Number(values.repeat), warmup = Number(values.warmup)
const control = values.control, stride = Number(values.stride)
const sample = values.games === undefined ? undefined : Number(values.games)
if (!positionals.length || positionals.some(path => !path.endsWith('.json')) ||
    ![workers, repeat, warmup, stride, sample ?? 1].every(n => Number.isSafeInteger(n) && n > 0) || workers > 64)
  throw Error('Expected WORKLOAD.json paths, positive counts and stride, and 1–64 workers')
if (control !== 'reference' && control !== 'registrations') throw Error('Unknown audit control')

const arms = [control, 'audit'] as const
function measure(path: string, rank: number) {
  const source = createHash('sha256')
  const read = (ext: string) => {
    const bytes = readFileSync(path.slice(0, -5) + ext + '.json')
    source.update(bytes).update('\0')
    return JSON.parse(bytes.toString('utf8'))
  }
  const spec: Workload = read(''), choices: number[][] = read('.choices'), { checked } = read('.audit')
  if ('ordinals' in spec || workers > spec.games || !Array.isArray(choices) || choices.length !== spec.games ||
      !Array.isArray(checked) || checked.length !== spec.games) throw Error('Expected a complete original schedule and audit')
  if (control === 'registrations' && !spec.forced_passes) throw Error('Continue comparison requires forced passes')
  const size = sample ?? spec.games
  if (size < workers || size > spec.games || !Number.isSafeInteger(size * stride))
    throw Error('Invalid sample size or stride')
  const deals = Array.from({ length: size }, (_, i) => i * stride % spec.games)
  const used = new Set(deals)
  if (used.size !== size) throw Error('Stride repeats a measured deal')
  // Preserve the original full-schedule warmup. On a subsample reserve
  // the first unused deals for warmup, split across workers in rank order.
  const warm = sample === undefined ? undefined : checked.map((_, i) => i).filter(i => !used.has(i))
  if (warm && warm.length < warmup * workers) throw Error('Not enough disjoint warmup deals')
  const checks = new Map(arms.map(arm => [arm, auditor(spec, arm)] as const))
  let games = 0, steps = 0, rows = 0
  const times = []
  for (let trial = -1; trial < repeat; trial++) {
    const seconds: Record<string, number> = { [control]: 0, audit: 0 }
    const n = trial < 0 ? warmup : Math.ceil((size - rank) / workers)
    for (let i = 0; i < n; i++) {
      const k = rank + i * workers
      const deal = trial < 0 ? warm?.[k] ?? k % spec.games : deals[k], old = checked[deal]
      for (const arm of ((trial + i + rank) % 2 ? [arms[1], arms[0]] : arms)) {
        const request = { deal, choices: choices[deal], complete: true }
        const check = checks.get(arm)!
        const start = performance.now()
        const row = check(request)
        seconds[arm] += (performance.now() - start) / 1000
        if (row.deal !== old.deal || row.digest !== old.digest || !row.winner || row.winner !== old.winner ||
            row.steps !== old.steps || row.passes !== old.passes || row.steps !== row.passes + choices[deal].length)
          throw Error('Audit mismatch in ' + arm + ' at ' + path + ' deal ' + deal)
      }
      if (trial === 0) {
        rows += choices[deal].length
        steps += old.steps
        games++
      }
    }
    if (trial >= 0) times.push(seconds)
  }
  return { games, rows, steps, times, source: source.digest('hex') }
}

if (values.rank !== undefined) {
  const rank = Number(values.rank)
  if (positionals.length !== 1 || !Number.isSafeInteger(rank) || rank < 0 || rank >= workers)
    throw Error('Bad audit shard')
  console.log(JSON.stringify(measure(positionals[0], rank)))
} else {
  const flags = 'bun' in process.versions ? ['--no-env-file', '--no-install'] : ['--experimental-strip-types']
  for (const path of positionals) {
    const parts = await Promise.all(Array.from({ length: workers }, async (_, rank) => {
      const { stdout } = await run(process.execPath, [...flags, fileURLToPath(import.meta.url), path,
        '--control', control, '--stride', String(stride), ...(sample === undefined ? [] : ['--games', String(sample)]),
        '--workers', String(workers), '--repeat', String(repeat), '--warmup', String(warmup), '--rank', String(rank)],
        { windowsHide: true })
      return JSON.parse(stdout) as ReturnType<typeof measure>
    }))
    const source = parts[0].source
    if (parts.some(p => p.source !== source)) throw Error('Changed replay inputs at ' + path)
    const sum = (key: 'games' | 'steps' | 'rows') => parts.reduce((s, p) => s + p[key], 0)
    // Sum the two sets of interleaved worker durations, not elapsed queue time.
    const workerSeconds = parts[0].times.map((_, i) => Object.fromEntries(arms.map(arm =>
      [arm, parts.reduce((s, p) => s + p.times[i][arm], 0)])))
    console.log(JSON.stringify({ path, source, control, workers, warmup, stride, games: sum('games'), rows: sum('rows'),
      steps: sum('steps'), passes: sum('steps') - sum('rows'), workerSeconds }))
  }
}
