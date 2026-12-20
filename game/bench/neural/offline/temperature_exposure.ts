/** E656. Keep every registered list and deal fixed while changing the training sampler.
 * bun bench/neural/offline/temperature_exposure.ts E633 E655 NEW_DIR
 */
import assert from 'node:assert/strict'
import { execFile } from 'node:child_process'
import { mkdirSync, readFileSync, writeFileSync } from 'node:fs'
import { join } from 'node:path'
import { promisify } from 'node:util'
import { group, measure, summarize } from './realized_coverage.ts'

const inputs = {
  dense: 'c056793457a4cc7b6fcb1e6e126bb571beffd7aa758aaf336634be46c188bbaf',
  aligned: '654f845cc2d7502cd69ffb4bb0f954be307aebc3836117fd97437d856131041a',
}
type Counts = ReturnType<typeof group>
const totals = ['games', 'steps', 'voluntary', 'singletons', 'forcedPasses'] as const

export function pool(rotations: Counts[]) {
  const out = group()
  assert.equal(rotations.length, 6)
  for (const g of rotations) {
    assert(g.games === 432 && g.steps === g.voluntary + g.singletons + g.forcedPasses)
    for (const key of totals) out[key] += g[key]
    for (const [id, row] of Object.entries(out.designs)) {
      for (const k of Object.keys(row) as (keyof typeof row)[]) {
        const n = g.designs[id][k]
        assert(Number.isInteger(n) && n >= 0 && n <= g.games)
        row[k] += n
      }
    }
  }
  return summarize(out)
}

async function main(dense: string, aligned: string, dest: string) {
  const rotations = Array.from({ length: 6 }, (_, i) => i)
  for (const i of rotations) {
    const workload = (root: string, mode: string) => readFileSync(join(root, (i < 3 ? 'a-' : 'b-') + mode,
      String(i % 3).padStart(4, '0') + '.json'))
    assert(workload(dense, 'dense').equals(workload(aligned, 'aligned')), 'Changed workload')
  }
  mkdirSync(dest)
  for (const mode of ['dense', 'aligned'] as const) {
    const parts = await Promise.all(rotations.map(async i => {
      const args = ['--no-env-file', '--no-install', process.argv[1], '--part', mode,
        mode === 'dense' ? dense : aligned, String(i)]
      const { stdout } = await promisify(execFile)(process.execPath, args, { encoding: 'utf8' })
      const row = JSON.parse(stdout)
      assert(row.mode === mode && row.index === i)
      return row.all as Counts
    }))
    const all = pool(parts)
    console.error(mode, all.games, all.steps, all.voluntary)
    writeFileSync(join(dest, mode+'.json'), JSON.stringify({ inputs: inputs[mode], all }), { flag: 'wx' })
  }
}

if (import.meta.main) {
  const [first, second, third, part] = process.argv.slice(2)
  if (first === '--part') {
    const index = Number(part)
    assert(second === 'dense' || second === 'aligned')
    const { all } = measure(third, second, inputs[second], index)
    console.log(JSON.stringify({ mode: second, index, all }))
  } else await main(first, second, third)
}
