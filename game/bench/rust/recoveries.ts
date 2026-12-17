/** Recheck accepted replacement games against a new Rust binary.
 * A recovered game can pass today even if the original, now illegal,
 * provisional choices cannot be played again. Never patch those choices. */
import { spawn } from 'node:child_process'
import { once } from 'node:events'
import { existsSync, readFileSync } from 'node:fs'
import { join } from 'node:path'
import { pipeline } from 'node:stream/promises'
import { parseArgs } from 'node:util'
import { auditor } from './audit.ts'
import { replay } from './policy_probe.ts'

type Audit = {
  replayed: number[]
  disputed: number[]
  checked: ReturnType<ReturnType<typeof auditor>>[]
}

function read(path: string) {
  return JSON.parse(readFileSync(path, 'utf8'))
}

export function recoveries(audit: Audit, retries: number[], disputed: number[], games: number) {
  const exact = (ids: number[], list: number[]) => {
    const set = new Set(list)
    return set.size === list.length && ids.length === list.length && new Set(ids).size === ids.length &&
      ids.every(i => Number.isSafeInteger(i) && i >= 0 && i < games && set.has(i))
  }
  if (!exact(audit.disputed, disputed) || !exact(audit.replayed, [...retries, ...disputed]) ||
      audit.checked.length !== games || audit.checked.some((row, i) => row.deal !== i || !row.winner))
    throw Error('Recovery evidence does not match the audited workload')
  return audit.replayed.map(deal => ({ deal, disputed: audit.disputed.includes(deal) }))
}

async function verify(exe: string, rows: ReturnType<typeof replay>, steps: number) {
  const child = spawn(exe, ['verify', '-'], { windowsHide: true, stdio: ['pipe', 'pipe', 'inherit'] })
  function* lines() {
    for (const row of rows) yield JSON.stringify(row) + '\n'
  }
  let output = ''
  child.stdout.setEncoding('utf8').on('data', chunk => { output += chunk })
  const [[code]] = await Promise.all([once(child, 'close'), pipeline(lines(), child.stdin)])
  const r = JSON.parse(output)
  if (r.games !== 1 || r.steps !== steps || r.truncated !== 0 ||
      ![0, 1].includes(code) || (code === 0) !== r.passed ||
      (r.passed && (r.complete !== 1 || r.checkedTensors !== steps || r.checkedMenus !== steps ||
        r.differentTensors || r.mismatched || r.unsupported)))
    throw Error('Inconsistent verification result')
  return { passed: r.passed as boolean, steps, checked: r.checkedTensors as number,
    unsupported: r.firstUnsupported?.reason, rule: r.ruleFailures[0]?.step, tensor: r.tensorFailures[0]?.step }
}

async function run(folder: string, exe: string, onlyDisputes: boolean) {
  const { iterations } = read(join(folder, 'args.json'))
  if (!Number.isSafeInteger(iterations) || iterations < 1) throw Error('Invalid training length')
  let games = 0, passed = 0, steps = 0, checked = 0
  for (let i = 0; i < iterations; i++) {
    const base = join(folder, String(i).padStart(4, '0'))
    const spec = read(base + '.json'), choices = read(base + '.choices.json')
    const audit: Audit = read(base + '.audit.json')
    const retries = existsSync(base + '.retry.json') ? read(base + '.retry.json').ordinals : []
    const disputed = existsSync(base + '.disputes.json') ? Object.keys(read(base + '.disputes.json')).map(Number) : []
    const referee = auditor(spec)
    for (const item of recoveries(audit, retries, disputed, spec.games)) {
      if (onlyDisputes && !item.disputed) continue
      const deal = item.deal, saved = audit.checked[deal]
      const evidence = referee({ deal, choices: choices[deal], complete: true })
      if (evidence.digest !== saved.digest || evidence.winner !== saved.winner ||
          evidence.steps !== saved.steps || evidence.passes !== saved.passes)
        throw Error('Changed TypeScript transcript at ' + base + '/' + deal)
      const result = await verify(exe, replay(spec, choices, deal), evidence.steps)
      games++
      passed += Number(result.passed)
      steps += result.steps
      checked += result.checked
      console.log(JSON.stringify({ iteration: i, ...item, ...result }))
    }
  }
  console.log(JSON.stringify({ folder, games, passed, steps, checked }))
  if (passed !== games) process.exitCode = 1
}

if (import.meta.main) {
  const { values } = parseArgs({ options: {
    lane: { type: 'string' }, exe: { type: 'string' }, disputed: { type: 'boolean' },
  } })
  if (!values.lane || !values.exe) throw Error('Use --lane DIRECTORY --exe BINARY [--disputed]')
  await run(values.lane, values.exe, !!values.disputed)
}
