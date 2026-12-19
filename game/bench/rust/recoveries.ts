/** Recheck accepted replacement games against a new Rust binary.
 * A recovered game can pass today even if the original, now illegal,
 * provisional choices cannot be played again. Never patch those choices. */
import assert from 'node:assert/strict'
import { createHash } from 'node:crypto'
import { spawn } from 'node:child_process'
import { once } from 'node:events'
import { existsSync, readFileSync } from 'node:fs'
import { basename, join } from 'node:path'
import { pipeline } from 'node:stream/promises'
import { parseArgs } from 'node:util'
import { Match } from '../../engine.ts'
import { POLICY_LIMIT } from './tensor.ts'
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

/** Retain every choice the worker made. Only complete the unplayed suffix.
 * The deterministic continuation is a diagnostic, never a training label. */
export function continuation(work: Parameters<typeof replay>[0], deal: number, prefix: number[]) {
  assert(work.current_links && work.forced_passes && !work.structured_runs && !work.linked_choices)
  assert(Number.isSafeInteger(deal) && deal >= 0 && deal < work.games && work.pairs.length === work.games)
  const [corp, runner] = work.pairs[deal]
  const game = new Match(work.seed + '/' + deal, corp, runner, undefined, undefined, false,
    corp.format === runner.format ? corp.format : undefined,
    { corp: { manualWindows: true }, runner: { manualWindows: true } }, 'headless')
  const choices: number[] = []
  let steps = 0
  while (!game.winner) {
    assert(steps < POLICY_LIMIT, 'Diagnostic continuation reached the rule step limit')
    const side = game.actingSeat, { actions } = game.project(side)
    const skip = steps > 0 && actions.length === 1 && actions[0].kind === 'continue'
    const pick: number = skip ? 0 : choices.length < prefix.length ? prefix[choices.length]
      : Math.max(0, actions.findIndex(a => a.kind === 'continue'))
    assert(Number.isSafeInteger(pick) && actions[pick], 'Invalid retired choice at step ' + steps)
    if (!skip) choices.push(pick)
    game.apply(side, actions[pick].key)
    steps++
  }
  assert.deepEqual(choices.slice(0, prefix.length), prefix, 'Choices beyond terminal')
  return choices
}

// Accept an extracted update from a verified archive. The ready marker
// binds every input to this update, including the original retry ordinals.
async function retired(path: string, exe: string) {
  assert(/\d{4}\.json$/.test(path), 'Expected a numbered workload')
  const stem = path.slice(0, -5), marker = read(stem + '.ready.json')
  function bound(tag: string) {
    const raw = readFileSync(stem + tag)
    const key = tag === '.retry.json' ? basename(stem) + tag : tag
    assert.equal(createHash('sha256').update(raw).digest('hex'), marker.files[key], 'Changed ' + key)
    return JSON.parse(raw.toString('utf8'))
  }
  const work = bound('.json'), audit: Audit = bound('.audit.json')
  const original: number[][] = bound('.provisional.json'), accepted: number[][] = bound('.choices.json')
  const retry = bound('.retry.json')
  const items = recoveries(audit, retry.ordinals, audit.disputed, work.games).filter(x => !x.disputed)
  assert(items.length && original.length === work.games && accepted.length === work.games)
  assert.equal(retry.seed, work.seed)
  assert.deepEqual(retry.pairs, retry.ordinals.map((i: number) => work.pairs[i]))
  const reference = auditor(work, 'reference'), fast = auditor(work)
  for (const { deal } of items) {
    const prefix = original[deal]
    const partial = reference({ deal, choices: prefix, complete: false })
    assert.equal(partial.winner, null, 'Retired game already terminal')
    const extended = continuation(work, deal, prefix)
    for (const [kind, choices] of [['continued', extended], ['accepted', accepted[deal]]] as const) {
      const request = { deal, choices, complete: true }
      const evidence = reference(request)
      assert.deepEqual(fast(request), evidence)
      if (kind === 'accepted') assert.deepEqual(evidence, audit.checked[deal])
      const tapes = accepted.slice()
      tapes[deal] = choices
      const result = await verify(exe, replay(work, tapes, deal), evidence.steps)
      console.log(JSON.stringify({ deal, kind, ...(kind === 'continued' ? { prefix: prefix.length, partial } : {}),
        evidence, result }))
      if (!result.passed) process.exitCode = 1
    }
  }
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
    lane: { type: 'string' }, retired: { type: 'string' }, exe: { type: 'string' }, disputed: { type: 'boolean' },
  } })
  if (!values.exe || !!values.lane === !!values.retired || (values.retired && values.disputed))
    throw Error('Use --exe BINARY with --lane DIRECTORY [--disputed] or --retired UPDATE.json')
  if (values.retired) await retired(values.retired, values.exe)
  else await run(values.lane!, values.exe, !!values.disputed)
}
