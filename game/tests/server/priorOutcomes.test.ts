import assert from 'node:assert/strict'
import { createHash } from 'node:crypto'
import test from 'node:test'
import { packBoard } from '../../engine/playback.ts'
import { cards, decks } from '../../catalog.ts'
import { extraAccess, run, compactLog } from '../../engine/logMessages.ts'
import { cardName, joinMessages } from '../../engine/messages.ts'
import { planHeist } from '../../heist/model.ts'
import { heistDeal } from '../../heist/setup.ts'
import { archiveStep, expandArchive, readStored, type ArchiveBase } from '../../server/boardStorage.ts'
import type { Match } from '../../server/model.ts'
import { deal, restorePosition } from '../../server/recording.ts'
import { eventsSince } from '../../engine/eventWindow.ts'
import type { BoardEvent, Side, View } from '../../types.ts'

// Captured from uninterrupted play on release 183 (1dba96b2). Each cold
// restore must reproduce the ordered semantic choices and full-information
// replay board, independently of bot policy and the private storage layout.
const games = [
  { seed: 'oracle-5', corp: 'starter-corp', runner: 'starter-runner', moves: 79, winner: 'corp', condition: 'flatline',
    digest: 'da545b0d03ed5201c07ca675de73f0124c5d1d193127e38bc4752d049d54f259' },
  { seed: 'oracle-2', corp: 'mirror', runner: 'docklands', moves: 90, winner: 'corp', condition: 'flatline',
    digest: 'cf7985ac23c16ff004c0190e29d0f1a0e64bdb3c9b93c756d36ff429fb719747' },
  { seed: 'oracle-1', corp: 'built', runner: 'conduit', moves: 104, winner: 'runner', condition: 'points',
    digest: '883eb8878fa2b8f5e594a8a9e93b92ec86f0181761710a7281a766936ca7e681' },
  { seed: 'oracle-4', job: 'warehouse', moves: 167, winner: 'runner', condition: 'bonusSecured',
    digest: '2afbf58525cd80e6f277f0d485cb65d86c027b551ca86c18d2506f1369f7187a' },
] as const

// The four frozen digests include a display hint for these exact templates.
// Restore the hint only in the historical comparison, after checking the
// entire current board. No English text needs to be rendered or parsed.
const lower183 = new Set([
  'Corp draws {n} card', 'Corp draws {n} cards', 'Runner draws {n} card', 'Runner draws {n} cards',
  'Corp keeps their hand', 'Corp takes a mulligan', 'Runner keeps their hand', 'Runner takes a mulligan',
  'Corp gains {credits}', 'Runner gains {credits}', 'Runner loses {credits}', 'Runner loses {clicks}',
  'Corp spends {clicks}', 'Runner spends {clicks}', 'Corp plays {card}', 'Runner plays {card}',
  'Runner discards {n}', 'Runner reveals {card}', 'Runner pays {credits} to trash',
  'Runner pays {credits} for +{n} strength',
])
const caption183: typeof compactLog = line => {
  const row = compactLog(line)
  if (row.turn !== undefined) return { ...row, variant: 'original' }
  const first = row.message.key === '@join' ? row.message.args?.[0] : row.message
  return typeof first === 'object' && lower183.has(first.key) ? { ...row, variant: 'lower' } : row
}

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
  // Like any release 183 save, this opening predates combined movement.
  Reflect.deleteProperty(game, 'timingVersion')
  let base: ArchiveBase | undefined
  let previous: Side | undefined
  const captions: NonNullable<View['logMessages']> = []
  const ordinals = [0]
  let historicalEvents: BoardEvent[] = []
  let eventCount = 0
  let priorBoard: ReturnType<typeof packBoard> | undefined
  for (let rev = 0; rev < prior.moves; rev++) {
    assert.equal(game.winner, undefined, 'premature win at revision ' + rev)
    const move = previous ? { kind: 'private' as const, actor: previous } : { kind: 'opening' as const }
    const frame = game.frame()
    const { bytes, base: written } = archiveStep({ frame, menu: game.menu() }, move, rev, base, game)
    base = expandArchive(readStored(bytes), rev, base)
    game = restorePosition(base, match)
    const menu = game.menu(), actor = game.actingSeat
    const index = createHash('sha256').update(seed + '/' + rev).digest().readUInt32BE() % menu.length
    // Compare the new links on every restored frame. Keep the historical
    // oracle unchanged by hashing exactly the fields release 183 published.
    const restored = game.project('omni')
    assert.deepEqual(packBoard(restored), written.boards.omni, 'Cold restore at revision ' + rev)
    // Release 183 had no Archives reveal caption. Rebuild its window
    // and event coordinates before comparing the historical digest.
    const first = restored.logCount! - restored.log.length
    assert.ok(ordinals.length - 1 >= first, 'Missing captions between consecutive moves')
    for (const line of restored.logMessages!.slice(ordinals.length - 1 - first)) {
      if (line.cause?.kind !== 'rule' || line.cause.rule !== 'breach-archives') captions.push(line)
      ordinals.push(captions.length)
    }
    historicalEvents.push(...eventsSince(restored, { eventCount }).map(e => ({ ...e, at: ordinals[e.at] })))
    delete restored.archivesRevealed
    restored.logCount = captions.length
    restored.logMessages = captions.slice(-restored.log.length)
    restored.log = restored.logMessages.map(line => line.raw)
    const floor = restored.logCount - restored.log.length
    historicalEvents = historicalEvents.filter(e => e.at > floor || (e.at === floor && e.offset))
    eventCount = restored.eventCount!
    delete restored.eventCount
    delete restored.resultAction
    delete restored.resultCause
    delete restored.receipts
    delete restored.boardReceipts
    delete restored.statChanges
    if (!restored.clickChanges?.some(c => c.source)) delete restored.clickChanges
    delete restored.runner.memorySources
    restored.logMessages = restored.logMessages?.map(({ cause, action, ...caption }) => caption)
    const events = historicalEvents.filter(e => e.kind !== 'effect' && e.kind !== 'turn' && e.kind !== 'order' && (e.kind !== 'look' || e.revealed))
    restored.events = events?.map(({ cause, action, ...event }) => {
      if (event.kind === 'look') return { kind: 'reveal', side: event.side, at: event.at }
      if (event.kind === 'play') delete event.grantedBy
      if (event.kind === 'aside') delete event.ids
      if (event.kind === 'run') delete event.replacedBy
      if (event.kind === 'play' || event.kind === 'purge') return { ...event, clickCost: undefined }
      if (event.kind === 'resolve') return { ...event, owner: undefined, ownerEvent: undefined }
      if (event.kind === 'forfeit') return { ...event, points: undefined }
      if (event.kind === 'transfer') {
        // Release 183 didn't name faceup Grip discards on the transfer.
        const gripDiscard = event.side === 'runner' && event.from === 'hand' && event.destination === 'discard'
        return { ...event, id: gripDiscard ? undefined : event.id, revealAt: undefined, revealEvent: undefined }
      }
      if (event.kind === 'run' && event.boost) return { ...event, boost: { ...event.boost, paymentAt: undefined } }
      return event
    })
    if (!restored.events?.length) delete restored.events
    for (const change of restored.resources ?? []) {
      delete change.action
      delete change.cause
      delete change.owner
      delete change.fundingEvent
      delete change.fundingAt
      delete change.activation
      // Only payments and run-event balances had an account handle.
      if (change.reason !== 'paid' && (!change.sourceId || cards[change.sourceId]?.type !== 'event')) {
        if (change.bankUid && !change.reason && change.amount < 0) change.sourceUid = change.bankUid
        delete change.bankUid
      }
    }
    for (const cascade of restored.cascades ?? []) {
      delete cascade.owner
      delete cascade.event
      delete cascade.action
    }
    const board = packBoard(restored, caption183)
    const last = priorBoard
    priorBoard = { ...board }
    // A public access allowance near the end of Warehouse moves the
    // window by one. Restore its displaced head and the old ordinals.
    if (heist && rev >= 164) {
      const first = board.logCount! - board.logMessages!.length + 1
      const bonus = 219
      assert.deepEqual(board.logMessages![bonus - first], compactLog(run(extraAccess(1), cardName(cards.docklands_pass))))
      const previousStart = last!.logCount! - last!.logMessages!.length + 1
      const displaced = last!.logMessages![first - 1 - previousStart]
      board.logMessages = [displaced, ...board.logMessages!.filter((_, i) => first + i !== bonus)]
      board.logCount = board.logCount! - 1
      board.events = [...last!.events!.filter(e => e.at === first - 1),
        ...board.events!.map(e => e.at > bonus ? { ...e, at: e.at - 1 } : e)]
    }
    hash.update(JSON.stringify([actor, menu, index, board], (key, value) => {
      // The older board omitted strength sources and the newer ice
      // annotations. The full comparison above still checks those fields.
      if (key === 'strengthSources' || key === 'creditLoss'
        || (key === 'granted' || key === 'endOnOddCost') && value === true) return undefined
      // Release 183 did not describe which cards a subroutine could install.
      if (key === 'subEffect' && (value?.installFrom || value?.installRequired || value?.iceOnly)) {
        const { installFrom, installRequired, iceOnly, ...priorEffect } = value
        if (!Object.keys(priorEffect).length) return undefined
        value = priorEffect
      }
      // Release 183 showed the free rez without the agenda that caused it.
      if (value?.key === '@join' && value.args[0]?.key === 'Corp rezzes {card} for {credits}') {
        const rez = value.args[0]
        assert.equal(rez.args.credits.args.n, 0)
        assert.deepEqual(value, joinMessages([rez, cardName(cards.send_a_message)]))
        value = rez
      }
      if (value?.key === '@join' && value.args[0]?.key === 'Runner reveals {card}') {
        const reveal = value.args[0]
        assert.deepEqual(value, joinMessages([reveal, cardName(cards.mutual_favor)]))
        value = reveal
      }
      // The Warehouse prize now names its public printing. Check it before
      // comparing the title-only representation in the original oracle.
      if (heist && value?.key === '@card' && value.args[0] === 'Switchboard') {
        assert.deepEqual(value.args, { 0: 'Switchboard', id: 'heist_agenda_switchboard' })
        value = { ...value, args: { 0: value.args[0] } }
      }
      return value && typeof value === 'object' && !Array.isArray(value)
        ? Object.fromEntries(Object.keys(value).sort().map(key => [key, value[key]])) : value
    }))
    game.apply(actor, game.wireKey(index))
    previous = actor
  }
  assert.equal(game.winner, prior.winner)
  assert.equal(game.winCondition, prior.condition)
  assert.equal(hash.digest('hex'), prior.digest)
})
