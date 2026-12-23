// Standalone reference fixture for tests/server/priorOutcomes.test.ts.
// The archived index chooses the TS input only. Rust locates the physical
// card and its terms on the restored board without using that index.
import { strict as assert } from 'node:assert'
import { createHash } from 'node:crypto'
import { writeFileSync } from 'node:fs'
import { decks } from '../../../../catalog.ts'
import { planHeist } from '../../../../heist/model.ts'
import { heistDeal } from '../../../../heist/setup.ts'
import { archiveStep, expandArchive, readStored } from '../../../../server/boardStorage.ts'
import { deal, restorePosition } from '../../../../server/recording.ts'

const fields = [
  'kind', 'server', 'id', 'mode', 'answer', 'access', 'card', 'pickPurpose',
  'target', 'abilityMode', 'creditCost', 'clickCost', 'sub', 'dynamic', 'breakCount',
]
const balance = p => [p.credits, p.clicks, p.points, p.hand.length, p.deck.length, p.discard.length]
const registration = d => ({ identity: { id: d.identity }, format: d.format })
const fixtures = []
for (const [seed, c, r, moves, winner, condition] of [
  ['oracle-5', 'starter-corp', 'starter-runner', 79, 'corp', 'flatline'],
  ['oracle-2', 'mirror', 'docklands', 90, 'corp', 'flatline'],
  ['oracle-1', 'built', 'conduit', 104, 'runner', 'points'],
  ['oracle-4', null, null, 167, 'runner', 'bonusSecured'],
]) {
  const heist = c ? undefined : planHeist('docklands_pass', 1, 1, 'warehouse')
  const { corp, runner, setup } = c ? { corp: decks[c], runner: decks[r] } : heistDeal(heist, seed)
  const match = {
    id: seed, seed, version: 'prior', branch: 0, heist, setup,
    seats: { corp: { deck: corp }, runner: { deck: runner } },
  }
  let g = deal(match), previous, base
  Reflect.deleteProperty(g, 'timingVersion')
  const lines = []
  const metadata = { seed, lists: g.lists, job: heist?.job }
  for (let rev = 0; rev < moves; rev++) {
    assert.equal(g.winner, undefined)
    const move = previous ? { kind: 'private', actor: previous } : { kind: 'opening' }
    const { bytes } = archiveStep({ frame: g.frame(), menu: g.menu() }, move, rev, base, g)
    base = expandArchive(readStored(bytes), rev, base)
    g = restorePosition(base, match)
    const seat = g.actingSeat
    const index = createHash('sha256').update(seed + '/' + rev).digest().readUInt32BE() % g.menu().length
    const offer = g.project(seat).actions[index]
    const action = Object.fromEntries(fields.filter(k => offer[k] != null).map(k => [k, offer[k]]))
    lines.push([seat, balance(g.corp), balance(g.runner), action])
    g.apply(seat, g.wireKey(index))
    previous = seat
  }
  assert.equal(g.winner, winner)
  assert.equal(g.winCondition, condition)
  fixtures.push({ match: metadata, corp: registration(corp), runner: registration(runner), winner, condition, lines })
}

// Keep a compact, reviewable line per decision.
const render = ({ lines, ...rest }) =>
  JSON.stringify(rest).slice(0, -1) + ',"lines":[\n' + lines.map(line => '  ' + JSON.stringify(line)).join(',\n') + '\n]}'
writeFileSync(new URL('prior.json', import.meta.url), '[\n' + fixtures.map(render).join(',\n') + '\n]\n')
