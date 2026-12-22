/** E1467. A paired development game on an archived engine.
 * The test seat is either the unaided learner or Hard playing its control.
 * The other seat uses the fixed rival, on the same deal in either case. */
import assert from 'node:assert/strict'
import { createHash } from 'node:crypto'
import { once } from 'node:events'
import { readFileSync } from 'node:fs'
import { endianness } from 'node:os'
import { resolve } from 'node:path'
import { createInterface } from 'node:readline'
import { pathToFileURL } from 'node:url'
import type { Memory } from '../../../ai.ts'
import type { Memory as GuardedMemory } from '../../guarded.ts'
import type { Side } from '../../../types.ts'
import { openEngine } from './catalog_oracle.ts'
import { checkVisible } from './catalog_preflight.ts'
import { encoder, profile, checkFrame, visibleInstalls, registration } from './expanded_catalog.ts'

const [root, rival, test, source, arm, ...extra] = process.argv.slice(2)
assert.ok(!extra.length && ['corp', 'runner'].includes(test) && (arm === test || arm === 'mirror'))
assert.ok(rival === 'hard' || rival === 'medium' || rival === 'guarded')
const level: 'hard' | 'medium' | 'guarded' = rival
const { catalog, lists, ext, Match } = await openEngine(root)
const { choose }: typeof import('../../../ai.ts') = await import(pathToFileURL(resolve(root, 'ai.ts')).href)
const { policyRoll }: typeof import('../../../policyRoll.ts') = await import(pathToFileURL(resolve(root, 'policyRoll.ts')).href)
const { choose: historical }: typeof import('../../guarded.ts') =
  await import(pathToFileURL(resolve(root, 'bench/guarded.ts')).href)
const raw = JSON.parse(readFileSync(source, 'utf8'))
assert.ok(Array.isArray(raw) && raw.length === 24)
const pairs = raw.map(row => registration(row, catalog, lists, ext.map))
assert.deepEqual(JSON.parse(JSON.stringify(pairs)), raw)
const { RunHistory, policyObservation, words, POLICY_LIMIT } = await encoder(ext)

function* play({ corp, runner, seed }: typeof pairs[number], deal: number) {
  const timing = { corp: { manualWindows: true }, runner: { manualWindows: true } }
  const g = new Match(seed, corp, runner, undefined, undefined, false, corp.format, timing, 'headless')
  const history = new RunHistory(), previous: Partial<Record<Side, number[]>> = {}
  const memory: Record<Side, Memory> = { corp: {}, runner: {} }
  const archive: Record<Side, GuardedMemory> = { corp: {}, runner: {} }
  const digest = createHash('sha256'), word = Buffer.allocUnsafe(4), choices: number[] = []
  let steps = 0, passes = 0
  while (!g.winner) {
    assert.ok(++steps <= POLICY_LIMIT, 'Unfinished game ' + seed)
    const side = g.actingSeat, projected = g.project(side), v = visibleInstalls(projected)
    assert.ok(v.side === side && v.actions.length)
    const opponent = side === 'corp' ? runner : corp
    // Follow sim.ts, including the scripted seat's compulsory prompts.
    const pilot = side === test ? 'hard' : level
    const key = side === arm ? undefined : pilot === 'guarded'
      ? historical(projected, 'hard', archive[side])
      : choose(projected, pilot, memory[side], pilot === 'hard' ? opponent.cards : undefined, true,
        policyRoll(seed, projected, g.decisionNumber))
    if (v.actions.length === 1 && v.actions[0].kind === 'continue') {
      if (side !== arm) assert.equal(key, v.actions[0].key)
      g.apply(side, v.actions[0].key)
      passes++
      continue
    }
    checkVisible(v, ext.map)
    const row = policyObservation(v, opponent.cards, previous[side], profile, history)
    const packed = words(row)
    checkFrame(packed, side, v.actions.length)
    const bytes = Buffer.from(packed.buffer, packed.byteOffset, packed.byteLength)
    if (endianness() === 'BE') bytes.swap16()
    word.writeUInt32LE(bytes.length)
    digest.update(word).update(bytes)
    const choice: number = side === arm ? yield { i: deal, side, row: bytes.toString('base64') }
      : v.actions.findIndex(a => a.key === key)
    assert.ok(Number.isSafeInteger(choice) && choice >= 0 && choice < v.actions.length, 'Illegal move ' + seed)
    assert.equal(v.actions.filter(a => a.key === v.actions[choice].key).length, 1, 'Ambiguous choice')
    choices.push(choice)
    word.writeUInt32LE(choice)
    digest.update(word)
    previous[side] = (row.historyActions ?? row.actions)[choice]
    g.apply(side, v.actions[choice].key)
  }
  return { choices, end: { deal, steps, passes, winner: g.winner, digest: digest.digest('hex') } }
}

async function send(value: unknown) {
  if (!process.stdout.write(JSON.stringify(value) + '\n')) await once(process.stdout, 'drain')
}

const input = createInterface({ input: process.stdin })
try {
  const replies = input[Symbol.asyncIterator]()
  const games = pairs.map(play), events = games.map(g => g.next())
  while (true) {
    const batch = events.flatMap(e => e.done ? [] : [e.value])
    if (!batch.length) break
    await send({ batch })
    const line = await replies.next()
    assert.ok(!line.done, 'Missing policy reply')
    const moves = JSON.parse(line.value)
    assert.ok(Array.isArray(moves) && moves.length === batch.length)
    batch.forEach(({ i }, j) => { events[i] = games[i].next(moves[j]) })
  }
  await send({ finished: events.map(e => { assert.ok(e.done); return e.value }) })
} finally {
  input.close()
  process.stdin.pause()
}
