// These complete lines use uninterrupted native play as the outcome
// oracle. The compatibility reader will load each parent independently.
import assert from 'node:assert/strict'
import { createHash } from 'node:crypto'
import { writeFileSync } from 'node:fs'
import { join } from 'node:path'
import { decks } from '../../catalog.ts'
import { Match } from '../../engine.ts'
import { playedMove } from '../../engine/playbackMove.ts'
import { planHeist } from '../../heist/model.ts'
import { heistDeal } from '../../heist/setup.ts'
import { archiveStep } from '../../server/boardStorage.ts'
import { position } from './continuation.mjs'

const samples = []
function line(name, g) {
  const frames = [], inputs = [], after = []
  const { seed, lists, spectators } = g
  samples.push({ line: name, frames, inputs, after, match: { seed, lists, spectators, job: g.heist?.job, intel: g.heist?.setup } })
  let base, playback = { kind: 'opening' }
  return (kind, mode) => {
    const actor = g.actingSeat, view = g.project(actor)
    const input = typeof kind === 'number' ? kind : view.actions.findIndex(a =>
      (a.kind === kind || a.mode === kind) && (mode === undefined || a.mode === mode) &&
      (!a.server || (name === 'installs' ? ['new', 'remote1'].includes(a.server) : a.server === 'hq')))
    assert.ok(input >= 0, name + ' ' + kind)
    const row = archiveStep({ frame: g.frame(false), menu: g.menu(), build: 'fixture-v3' }, playback, frames.length, base, g)
    frames.push(row.bytes.toString('base64'))
    base = row.base
    inputs.push(input)
    const key = g.wireKey(input)
    playback = playedMove(view, key, {}, actor, g.playbackMode(actor, key))
    g.apply(actor, key)
    after.push(position(g))
  }
}

for (const [id, contest] of [['konjin', 'psi'], ['winchester', 'trace']]) {
  const g = new Match('interaction', { ...decks['starter-corp'], cards: { [id]: 20 } },
    { ...decks['starter-runner'], cards: { cleaver: 20 } }, undefined, undefined, true)
  g.corp.badPub = 1
  g.manualFunding.runner = true
  const act = line(contest, g)
  for (const kind of ['keep', 'keep', 'play', 'credit', 'credit', 'end-turn', 'run', 'rez']) act(kind)
  if (contest === 'trace') act('continue')
  act('choice', 1)
  act('choice', 2)
  act('choice', 1)
}

{
  const g = new Match('swap-sample', { ...decks['starter-corp'], identity: 'a_teia_ip_recovery',
    cards: { humanoid_resources: 15, hedge_fund: 5 } }, { ...decks['starter-runner'], cards: { cleaver: 20 } })
  const act = line('installs', g)
  for (const kind of ['keep', 'keep', 'play', 'decline', 'rez', 'credit', 'credit', 'end-turn',
    'credit', 'credit', 'credit', 'credit', 'end-turn', 'ability', 'select', 'select', 'decline', 'select']) act(kind)
  assert.equal(g.corp.discard.filter(p => p.id === 'hedge_fund').length, 1)
}

{
  const seed = 'oracle-4'
  const heist = planHeist('docklands_pass', 1, 1, 'warehouse')
  const { corp, runner, setup } = heistDeal(heist, seed)
  const g = new Match(seed, corp, runner, { heist, setup })
  const act = line('warehouse', g)
  for (let rev = 0; rev < 167; rev++)
    act(createHash('sha256').update(seed + '/' + rev).digest().readUInt32BE() % g.menu().length)
  assert.equal(g.winCondition, 'bonusSecured')
}

writeFileSync(join(process.argv[2], 'chains.mjs.jsonl'), samples.map(s => JSON.stringify(s)).join('\n') + '\n')
