/** Recheck original and accepted replacement games against a new Rust binary.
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
import { forcedPasses, POLICY_LIMIT } from './tensor.ts'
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

async function verify(exe: string, rows: ReturnType<typeof replay>, steps: number, listeners = false) {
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
  if (listeners && r.passed && (r.listeners?.checked !== steps + 1 || r.checkedStates !== steps + 1))
    throw Error('Incomplete listener or state verification')
  return { passed: r.passed as boolean, steps, checked: r.checkedTensors as number,
    ...(listeners ? { states: r.checkedStates, listeners: r.listeners?.checked } : {}),
    unsupported: r.firstUnsupported?.reason, rule: r.ruleFailures[0]?.step, tensor: r.tensorFailures[0]?.step }
}

function manualGame(work: Parameters<typeof replay>[0], deal: number) {
  assert(work.current_links && work.forced_passes && !work.structured_runs && !work.linked_choices)
  assert(Number.isSafeInteger(deal) && deal >= 0 && deal < work.games && work.pairs.length === work.games)
  const [corp, runner] = work.pairs[deal]
  return new Match(work.seed + '/' + deal, corp, runner, undefined, undefined, false,
    corp.format === runner.format ? corp.format : undefined,
    { corp: { manualWindows: true }, runner: { manualWindows: true } }, 'headless')
}

/** Retain every choice in the verified prefix. The deterministic continuation
 * is a diagnostic, never a training label. */
export function continuation(work: Parameters<typeof replay>[0], deal: number, prefix: number[]) {
  const game = manualGame(work, deal)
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

type Disagreement = {
  referee: Audit['checked'][number] | { deal: number; mismatch: number }
  native: { i: number; steps: number; forced_passes: number; winner: string }
  digest: string
}

function checkNative(deal: number, choices: number[], { native, digest }: Disagreement) {
  assert(native.i === deal && (native.winner === 'corp' || native.winner === 'runner') &&
    /^[a-f0-9]{64}$/.test(digest), 'Missing original terminal evidence')
  assert(Array.isArray(choices) && choices.every(n => Number.isSafeInteger(n) && n >= 0))
  const { steps, forced_passes: passes } = native
  assert(Number.isSafeInteger(passes) && passes >= 0 && steps === choices.length + passes && steps <= POLICY_LIMIT,
    'Original action count disagrees with receipt')
}

// Only a complete original with a terminal TS receipt is comparable here.
// Never substitute the accepted receipt, even when the two outcomes agree.
export function originalReceipt(deal: number, choices: number[], conflict: Disagreement) {
  const { native, referee, digest } = conflict
  checkNative(deal, choices, conflict)
  assert(!('mismatch' in referee) && referee.deal === deal && referee.winner, 'Missing original terminal evidence')
  assert(/^[a-f0-9]{64}$/.test(referee.digest))
  const { steps, passes } = referee
  assert(Number.isSafeInteger(passes) && passes >= 0 && steps === choices.length + passes && steps <= POLICY_LIMIT,
    'Original action count disagrees with receipt')
  assert(digest !== referee.digest || native.steps !== referee.steps || native.winner !== referee.winner,
    'Missing original disagreement')
  return referee
}

// A mismatch records a rule step, not a policy index. Recover the mapping
// without consuming a choice for sole Continues. An extra answer after
// a win needs its own confirmed terminal prefix, never a continuation.
export function invalidPrefix(work: Parameters<typeof replay>[0], deal: number, choices: number[],
  conflict: Disagreement, reference = auditor(work, 'reference'), fast = auditor(work)) {
  checkNative(deal, choices, conflict)
  const { referee } = conflict
  assert('mismatch' in referee, 'Expected a mismatch receipt')
  const { mismatch } = referee
  assert.deepEqual(referee, { deal, mismatch })
  assert(Number.isSafeInteger(mismatch) && mismatch >= 0 && mismatch < POLICY_LIMIT)
  const game = manualGame(work, deal)
  let step = 0
  for (const [index, choice] of choices.entries()) {
    const side = game.actingSeat, actions = game.winner ? [] : game.project(side).actions
    assert(game.winner || actions.length, 'Empty legal menu')
    if (choice >= actions.length) {
      assert.equal(step, mismatch, 'First illegal choice disagrees with recorded rule step')
      const prefix = choices.slice(0, index)
      const request = { deal, choices: prefix, complete: !!game.winner }
      const partial = reference(request)
      assert.deepEqual(fast(request), partial)
      assert(partial.winner === (game.winner ?? null) && partial.steps === step && partial.passes === step - index)
      for (const check of [reference, fast]) {
        assert.throws(() => check({ deal, choices, complete: false }),
          (e: unknown) => e instanceof Error && 'step' in e && e.step === step)
      }
      return { prefix, partial, invalid: { step, index, choice, available: actions.length } }
    }
    assert(step < mismatch, 'Legal choice at recorded mismatch')
    game.apply(side, actions[choice].key)
    step++
    step += forcedPasses(game, step).passes
  }
  throw Error('No illegal choice on original tape')
}

// Accept an extracted update from a verified archive. The ready marker
// binds every input to this update, including the original retry ordinals.
async function review(path: string, exe: string, disputed: boolean, allowInvalid: boolean, listeners: boolean) {
  assert(/^\d{4}\.json$/.test(basename(path)), 'Expected a numbered workload')
  const stem = path.slice(0, -5), marker = read(stem + '.ready.json')
  function bound(tag: string) {
    const raw = readFileSync(stem + tag)
    const key = ['.retry.json', '.referee.json'].includes(tag) ? basename(stem) + tag : tag
    assert.equal(createHash('sha256').update(raw).digest('hex'), marker.files[key], 'Changed ' + key)
    return JSON.parse(raw.toString('utf8'))
  }
  const work = bound('.json'), audit: Audit = bound('.audit.json')
  const original: number[][] = bound(disputed ? '.disputed.json' : '.provisional.json')
  const accepted: number[][] = bound('.choices.json')
  function subset(tag: string): number[] {
    const retry = bound(tag)
    assert.equal(retry.seed, work.seed)
    assert.deepEqual(retry.pairs, retry.ordinals.map((i: number) => work.pairs[i]))
    return retry.ordinals
  }
  const conflicts: Record<number, Disagreement> = disputed ? bound('.disputes.json') : {}
  const ids = disputed ? Object.keys(conflicts).map(Number) : audit.disputed
  if (disputed) assert.deepEqual(subset('.referee.json'), ids)
  const retries = !disputed || audit.replayed.length > ids.length ? subset('.retry.json') : []
  const items = recoveries(audit, retries, ids, work.games).filter(x => x.disputed === disputed)
  assert(items.length && original.length === work.games && accepted.length === work.games)
  const reference = auditor(work, 'reference'), fast = auditor(work)
  for (const { deal } of items) {
    const conflict = conflicts[deal]
    const mismatch = disputed && 'mismatch' in conflict.referee
    assert(!mismatch || allowInvalid, 'A mismatch receipt requires the --invalid-choice diagnostic')
    const diagnostic = mismatch ? invalidPrefix(work, deal, original[deal], conflict, reference, fast) : undefined
    const prefix = diagnostic?.prefix ?? original[deal]
    const partial = disputed ? diagnostic?.partial : reference({ deal, choices: prefix, complete: false })
    if (!disputed) assert.equal(partial?.winner, null, 'Retired game already terminal')
    const first = partial && !partial.winner ? continuation(work, deal, prefix) : prefix
    const firstKind = partial?.winner ? 'terminal-prefix'
      : diagnostic ? 'invalid-continuation' : disputed ? 'original' : 'continued'
    for (const [kind, choices] of [[firstKind, first], ['accepted', accepted[deal]]] as const) {
      const request = { deal, choices, complete: true }
      const evidence = reference(request)
      assert.deepEqual(fast(request), evidence)
      if (kind === 'accepted') assert.deepEqual(evidence, audit.checked[deal])
      if (kind === 'original') assert.deepEqual(evidence, originalReceipt(deal, prefix, conflicts[deal]))
      if (kind === 'terminal-prefix') assert.deepEqual(evidence, partial)
      const tapes = accepted.slice()
      tapes[deal] = choices
      const result = await verify(exe, replay(work, tapes, deal, undefined, listeners), evidence.steps, listeners)
      console.log(JSON.stringify({ deal, kind,
        ...(kind !== 'accepted' && partial ? { prefix: prefix.length, invalid: diagnostic?.invalid,
          ...(partial.winner ? { extraChoices: original[deal].length - prefix.length } : { partial }) } : {}),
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
    lane: { type: 'string' }, retired: { type: 'string' }, conflict: { type: 'string' },
    exe: { type: 'string' }, disputed: { type: 'boolean' }, 'invalid-choice': { type: 'boolean' },
    listeners: { type: 'boolean' },
  } })
  if (!values.exe || (values.lane && values.listeners) ||
      [values.lane, values.retired, values.conflict].filter(Boolean).length !== 1 ||
      (!values.lane && values.disputed) || (!values.conflict && values['invalid-choice']))
    throw Error('Use --exe BINARY with --lane DIRECTORY [--disputed], --retired UPDATE.json [--listeners] or --conflict UPDATE.json [--invalid-choice] [--listeners]')
  if (values.lane) await run(values.lane, values.exe, !!values.disputed)
  else await review(values.conflict || values.retired!, values.exe, !!values.conflict, !!values['invalid-choice'], !!values.listeners)
}
