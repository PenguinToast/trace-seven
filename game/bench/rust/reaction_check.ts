/** Run a single manual-order case or verify a whole family against the same native binary. */
import { spawnSync } from 'node:child_process'
import { parseArgs } from 'node:util'
import type { trace } from './oracle.ts'

type Row = ReturnType<typeof trace> extends Generator<infer T> ? T : never
type Options = { verify?: string; index?: number; quiet?: boolean; onMatch?: (rows: Row[]) => void }

// Count only sources offered together to the same player in a real menu.
// Two physical copies are a distinct pair even when their print IDs agree.
export function orderCoverage(event: string) {
  const pairs = new Set<string>()
  return {
    onMatch(rows: Row[]) {
      for (const r of rows) {
        if (r.type !== 'step' || r.actions[0]?.pickPurpose !== 'order') continue
        const ids = r.actions.flatMap(a => a.trigger === event && a.id ? [a.id] : []).sort()
        for (let i = 0; i < ids.length; i++)
          for (let j = i + 1; j < ids.length; j++) pairs.add(ids[i] + '+' + ids[j])
      }
    },
    pairs: () => [...pairs].sort(),
  }
}

export function reactionCases<P extends object>(cases: readonly P[], probe: (plan: P) => Row[], canFinish = false) {
  return ({ verify, index: only, quiet, onMatch }: Options) => {
    if (!cases.length || (only !== undefined && !cases[only])) throw Error('Unknown or empty reaction case')
    let matched = 0, total = 0, decisions = 0
    for (const [index, plan] of cases.entries()) {
      if (only !== undefined && index !== only) continue
      const rows = probe(plan), steps = rows.length - 2, end = rows.at(-1)
      if (steps < 1 || rows[0]?.type !== 'game' || !rows[0].tensors ||
          end?.type !== 'end' || end.step !== steps || (!canFinish && !end.truncated)) {
        throw Error('Invalid reference trace for case ' + index)
      }
      const input = rows.map(row => JSON.stringify(row) + '\n').join('')
      if (!verify) { process.stdout.write(input); continue }
      const result = spawnSync(verify, ['verify', '-'], { input, encoding: 'utf8', windowsHide: true })
      if (result.error) throw result.error
      if (!result.stdout) throw Error('Verifier failed: ' + result.stderr)
      // A matching prefix exits 1 too. Require a complete tensor and menu comparison.
      const r = JSON.parse(result.stdout), terminal = !end.truncated
      const ok = result.status === (terminal ? 0 : 1) && r.passed === terminal && r.games === 1 &&
        r.truncated === Number(!terminal) && r.complete === Number(terminal) &&
        r.prefixSteps === steps && r.checkedMenus === steps && r.checkedTensors === steps &&
        r.differentTensors === 0 && r.mismatched === 0 && r.unsupported === 0
      if (!quiet || !ok) console.log(JSON.stringify({ index, ...plan, steps, ...(canFinish && { terminal }),
        matched: ok, prefix: r.prefixSteps, first: r.firstUnsupported ?? r.ruleFailures[0] ?? r.tensorFailures[0] }))
      if (!ok) process.exitCode = 1
      else onMatch?.(rows)
      matched += Number(ok)
      total++
      decisions += steps
    }
    return { matched, total, decisions }
  }
}

export function runCases(check: (options: Options) => void) {
  const { values } = parseArgs({ options: { case: { type: 'string' }, verify: { type: 'string' } } })
  check({ verify: values.verify, index: values.case === undefined ? undefined : Number(values.case) })
}
