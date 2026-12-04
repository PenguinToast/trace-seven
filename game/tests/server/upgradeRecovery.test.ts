import assert from 'node:assert/strict'
import test from 'node:test'
import { deflateSync } from 'node:zlib'
import { decks } from '../../catalog.ts'
import type { Match } from '../../server/model.ts'
import { deal, decode, encode, moveFrom, type Step } from '../../server/recording.ts'
import { needsRecoveryUpgrade, upgradeRecoveryPath } from '../../server/upgradeRecovery.ts'
import { legacyMatches } from '../../server/legacyRecording.ts'
import type { Side } from '../../types.ts'
import { add, install } from '../rulings/corpRulingsHelpers.ts'

const seat = (side: Side) => ({ owner: side, name: side, ready: true, deck: decks['starter-' + side] })
const match: Match = { id: 'migration', title: 'Historical match', at: 0, head: 3, revision: 3, branch: 1,
  shares: [], votes: [], version: 'last-address/2-old', seats: { corp: seat('corp'), runner: seat('runner') },
  room: 'room', memory: {}, seed: 'recovery-upgrade' }

function recording() {
  const game = deal(match)
  const opening = game.frame()
  opening.spectator = deal({ ...match, spectators: true }).project('spectator')
  const steps: Step[] = [{ rev: 0, parent: -1, side: 'corp', key: '', frame: deflateSync(JSON.stringify(opening)) }]
  const key = game.project('corp').actions.find(a => a.kind === 'keep')!.key
  game.record('corp', key)
  const state = game.frame()
  state.corp.log.push('An original caption')
  const raw = deflateSync(JSON.stringify({ frame: state, menu: game.menu() }))
  steps.push({ rev: 1, parent: 0, side: 'corp', key, frame: raw })
  const oldDigest = game.recoveryDigest(1)
  const input = game.record('runner', 'concede')
  steps.push({ rev: 3, parent: 1, side: 'runner', key: JSON.stringify({ key: 'concede', input, parentDigest: oldDigest }),
    frame: encode(game.frame(), game.menu(), game.recoveryDigest(1), 'schema-3-writer') })
  return { steps, digest: game.recoveryDigest() }
}

test('mixed positional, semantic and older digest formats retain all historical views and original writer identity', async () => {
  const { steps, digest } = recording()
  assert.ok(needsRecoveryUpgrade(steps))
  const upgraded = [...(await upgradeRecoveryPath(match, steps)).values()]
  assert.equal(upgraded.length, 3)
  for (const [i, step] of upgraded.entries()) {
    assert.deepEqual(decode(step).frame, decode(steps[i]).frame)
    assert.ok(/^2:/.test(decode(step).digest!))
    if (i) assert.equal(moveFrom(step.key).parentDigest, decode(upgraded[i - 1]).digest)
  }
  assert.equal(decode(upgraded[2]).digest, digest)
  assert.equal(decode(upgraded[2]).build, 'schema-3-writer')
  assert.equal(needsRecoveryUpgrade(upgraded), false)
  assert.equal((await upgradeRecoveryPath(match, upgraded)).size, 0)
})

test('divergent original private boards, parent digests and missing ancestors reject conversion of the whole branch', async () => {
  const { steps } = recording()
  const saved = decode(steps[1])
  saved.frame.runner.runner.hand.reverse()
  const corrupted = { ...steps[1], frame: encode(saved.frame, saved.menu!) }
  await assert.rejects(upgradeRecoveryPath(match, [steps[0], corrupted, steps[2]]), /board differs at revision 1/)
  const move = moveFrom(steps[2].key)
  await assert.rejects(upgradeRecoveryPath(match, [steps[0], steps[1],
    { ...steps[2], key: JSON.stringify({ ...move, parentDigest: '2:' + '0'.repeat(64) }) }]), /digest differs at revision 1/)
  await assert.rejects(upgradeRecoveryPath(match, [steps[0], steps[2]]), /ancestry/)
})

test('old projections can omit modifier summaries while original limits, points and recorded summaries remain evidence', () => {
  const game = deal(match)
  install(game, 't400_memory_diamond')
  const agenda = add(game, 'superconducting_hub')
  game.move(agenda, 'scored', 'corp')
  const saved = game.frame()
  assert.ok(saved.runner.runner.handSizeSources?.length)
  assert.equal(saved.runner.corp.scored[0].scoreEffect, true)
  delete saved.runner.runner.handSizeSources
  delete saved.runner.corp.scored[0].scoreEffect
  assert.ok(legacyMatches(game.frame(), saved, false))
  saved.runner.runner.handSize++
  assert.equal(legacyMatches(game.frame(), saved, false), false)
  saved.runner.runner.handSize--
  saved.runner.corp.scored[0].scoreEffect = false
  assert.equal(legacyMatches(game.frame(), saved, false), false)
})
