import assert from 'node:assert/strict'
import { createHash } from 'node:crypto'
import test from 'node:test'
import { decks } from '../../catalog.ts'
import { planHeist } from '../../heist/model.ts'
import { heistDeal } from '../../heist/setup.ts'
import { archiveStep, expandArchive, readStored, verifyPosition, type ArchiveBase } from '../../server/boardStorage.ts'
import type { Match } from '../../server/model.ts'
import { deal, restorePosition } from '../../server/recording.ts'
import type { Side } from '../../types.ts'

// Captured with uninterrupted play at 15c36e10. The same deterministic
// choices must still be available after *every* cold start. Commit to the
// ordered semantic options and v2 private state, independent of bot policy,
// display text and the layout of the v3 save.
const games = [
  { seed: 'oracle-5', corp: 'starter-corp', runner: 'starter-runner', moves: 79, winner: 'corp', condition: 'flatline',
    digest: 'f7bb71ccc1f5889c93a75e418a252883e68a93d961a141a096f613830684e680' },
  { seed: 'oracle-2', corp: 'mirror', runner: 'docklands', moves: 90, winner: 'corp', condition: 'flatline',
    digest: '448e0076b56f99f78d1bca85a2f9e70b3f9b85d1c37e4b74c951185855585914' },
  { seed: 'oracle-1', corp: 'built', runner: 'conduit', moves: 104, winner: 'runner', condition: 'points',
    digest: '51653b7fdc334229fa73525dfdb947a0d436a236b9612f2cfab34fa0fc560736' },
  { seed: 'oracle-4', job: 'warehouse', moves: 167, winner: 'runner', condition: 'bonusSecured',
    digest: 'e4bd7fca0a1801c350d3d6c10a2f97aefd868a1154ec90aa4b22c2cfea091538' },
] as const

for (const prior of games) test('prior outcomes after cold recovery: ' + ('job' in prior ? prior.job : prior.corp), () => {
  const { seed } = prior
  const heist = 'job' in prior ? planHeist('docklands_pass', 1, 1, prior.job) : undefined
  const { corp, runner, setup } = 'corp' in prior
    ? { corp: decks[prior.corp], runner: decks[prior.runner], setup: undefined }
    : heistDeal(heist!, seed)
  const match: Match = {
    id: seed, title: seed, seed, version: 'prior', at: 0, head: 0, revision: 0, branch: 0,
    shares: [], votes: [], memory: {}, heist, setup,
    seats: {
      corp: { owner: 'c', name: 'Corp', ready: true, deck: corp },
      runner: { owner: 'r', name: 'Runner', ready: true, deck: runner },
    },
  }
  const hash = createHash('sha256')
  let game = deal(match)
  let base: ArchiveBase | undefined
  let previous: Side | undefined
  for (let rev = 0; rev < prior.moves; rev++) {
    assert.equal(game.winner, undefined, 'premature win at revision ' + rev)
    const move = previous ? { kind: 'private' as const, actor: previous } : { kind: 'opening' as const }
    const { bytes } = archiveStep({ frame: game.frame(), menu: game.menu() }, move, rev, base, game)
    const stored = readStored(bytes)
    base = expandArchive(stored, rev, base)
    verifyPosition(base, stored)
    const restored = restorePosition(base, match)
    // Only the historical digest needs the rolling hash of accepted answers.
    restored.copyLegacyAnswers(game)
    game = restored
    const menu = game.menu(), actor = game.actingSeat
    const index = createHash('sha256').update(seed + '/' + rev).digest().readUInt32BE() % menu.length
    hash.update(JSON.stringify([actor, menu, index, game.recoveryDigest()]))
    game.apply(actor, game.wireKey(index))
    previous = actor
  }
  assert.equal(game.winner, prior.winner)
  assert.equal(game.winCondition, prior.condition)
  assert.equal(hash.update(game.recoveryDigest()).digest('hex'), prior.digest)
})
