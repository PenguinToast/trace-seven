import assert from 'node:assert/strict'
import test from 'node:test'
import type { BoardPlan } from '../../protocol.ts'
import { puzzlePlan, puzzleReply } from '../../puzzles/moves.ts'
import { puzzleSelection } from '../../puzzles/recording.ts'
import { sample } from '../../puzzles/starters.ts'
import { puzzleAuthorPlay } from '../../server/puzzleAuthorPlay.ts'
import { puzzleSolution } from '../../server/puzzleSolution.ts'
import { validateDraft } from '../../server/puzzleValidation.ts'
import type { View } from '../../types.ts'
import { localServer, session } from './testServer.ts'

function opening() {
  const puzzle = sample('corp', s => s)
  puzzle.active = 'runner'
  puzzle.decisions = []
  const input = { mode: 'record', puzzle }
  const capture = () => puzzleAuthorPlay({ ...input, capture: true })
  function record(key: string, plan?: BoardPlan) {
    const { view, offer } = capture()
    assert(offer)
    const move = plan ? puzzleSelection(view, key, plan, offer.options) : offer.options.find(o => o.key === key)?.move
    assert(move)
    puzzle.decisions!.push({ at: offer.step.at, move })
    return move
  }
  return { puzzle, input, capture, record }
}

const hq = (view: View) => view.servers.find(s => s.id === 'hq')!
const broken = (view: View) => hq(view).ice[0].subs?.map(s => s.broken)

test('A scripted run target leaves the server surcharge for a separate reply', () => {
  const { puzzle, capture, record } = opening()
  puzzle.corp.identity = 'earth_station_sea_headquarters'
  puzzle.runner.hand = ['jailbreak']
  puzzle.servers![0].ice = ['maskirovka']
  const { view } = capture()
  record(view.actions.find(a => a.id === 'jailbreak')!.key, { runServer: 'hq' })
  const payment = capture().view
  assert.equal(payment.run, undefined)
  assert.equal(payment.runner.credits, view.runner.credits)
  record(payment.actions.find(a => a.answer)!.key)
  const after = capture().view
  assert.equal(after.run?.server, 'hq')
  assert.equal(after.runner.credits, view.runner.credits - 1)
})

test('A recorded install targets one facedown ice without disclosing its name and skips a missing host', () => {
  const { puzzle, capture, record } = opening()
  puzzle.clicks = 2
  puzzle.runner.hand = ['tranquilizer']
  puzzle.servers![0].ice = [{ id: 'palisade', rezzed: false }, { id: 'palisade', rezzed: false }]
  const { view } = capture()
  const install = view.actions.find(a => a.id === 'tranquilizer')!
  const move = record(install.key, { iceHost: hq(view).ice[1].uid })
  assert.deepEqual(move.bundle, { iceHost: { slot: 'hq.ice.2' } })
  const after = capture().view
  assert(hq(after).ice.every(c => !c.id))
  assert.equal(hq(after).ice[0].hosted?.length ?? 0, 0)
  assert.equal(hq(after).ice[1].hosted?.[0].uid, install.card)
  puzzle.servers![0].ice.pop()
  const changed = capture()
  assert(changed.view.actions.some(a => a.id === 'tranquilizer'))
  assert.equal(changed.view.runner.clicks, 2)
  assert.equal(puzzleReply(changed.view, puzzlePlan(puzzle, 0), {}, () => changed.offer!.board), undefined)
})

test('An opponent install on the rig retains the host discount', () => {
  const { puzzle, capture, record } = opening()
  puzzle.clicks = 2
  puzzle.rig = ['hackerspace']
  puzzle.runner.hand = ['dr_nuka_vrolyck']
  const { view } = capture()
  const install = view.actions.find(a => a.id === 'dr_nuka_vrolyck')!
  record(install.key, { rigHost: view.rig[0].uid })
  const after = capture().view
  assert.equal(after.rig[0].hosted?.[0].uid, install.card)
  assert.equal(after.runner.credits, view.runner.credits)
  assert.equal(after.runner.clicks, 1)
})

test('A recorded selective break follows the public encounter without naming the hidden R&D copy', () => {
  const { puzzle, capture, record } = opening()
  puzzle.corp.deck = ['herald', 'hedge_fund']
  puzzle.servers = []
  puzzle.rig = ['gordian_blade']
  puzzle.runner.credits = 10
  record(capture().view.actions.find(a => a.kind === 'run' && a.server === 'rd')!.key)
  record(capture().view.actions.find(a => a.kind === 'continue')!.key)
  const { view, offer } = capture()
  assert.equal(offer!.step.at.ice, 'herald')
  assert.equal(offer!.step.at.copy, undefined)
  const breaker = view.actions.find(a => a.breakQuote)!
  const move = record(breaker.key, { breakPlan: { ice: breaker.breakQuote!.ice, subs: [1] } })
  assert.deepEqual(move.bundle, { breakPlan: { ice: { slot: 'encounter.1', id: 'herald' }, subs: [1] } })
  const after = capture().view
  assert.equal(after.runner.credits, view.runner.credits - 1)
  assert.deepEqual(after.run!.temporaryIce!.subs!.map(s => s.broken), [false, true])
})

function encounter() {
  const rec = opening()
  rec.puzzle.rig = [{ id: 'audrey_v2', counters: { virus: 1 } }]
  rec.puzzle.runner.hand = ['jailbreak', 'sure_gamble', 'sure_gamble', 'creative_commission', 'steelskin_scarring']
  rec.puzzle.servers![0].ice = ['pharos']
  const play = rec.capture().view.actions.find(a => a.id === 'jailbreak')!
  rec.record(play.key, { runServer: 'hq' })
  const { view } = rec.capture()
  assert.equal(view.run?.server, 'hq')
  const pump = view.actions.find(a => a.gripBreak)!
  const pay = (cards: string[]) =>
    rec.record(pump.key, { gripBreak: { ice: pump.gripBreak!.ice, subs: [0, 2], cards } })
  return { ...rec, pay, cards: view.runner.hand.map(c => c.uid) }
}

test('With no virus left, the scripted break cannot fall back to trashing a grip card for strength', () => {
  const { puzzle, cards, pay, capture } = encounter()
  pay([cards[1], cards[2]])
  puzzle.rig = [{ id: 'audrey_v2', counters: { virus: 0 } }]
  const { view, offer } = capture()
  assert(view.actions.some(a => a.gripPump && !a.gripBreak))
  assert.equal(offer!.step.rule, undefined)
  assert.deepEqual(view.runner.hand.map(c => c.uid), cards)
})

test('Trashing Steelskin interrupts a scripted break and leaves the remaining payment unspent', () => {
  const { cards, pay, capture, record } = encounter()
  pay([cards[3], cards[1]])
  const prompt = capture().view
  assert.match(prompt.prompt!, /Steelskin/)
  record(prompt.actions.find(a => a.answer)!.key)
  const after = capture().view
  assert(after.runner.hand.some(c => c.uid === cards[1]))
  assert.equal(after.rig[0].counters?.virus, 1)
  assert.deepEqual(broken(after), [false, false, false])
  assert.equal(after.actions.find(a => a.gripBreak)?.gripBreak?.cards, 1)
})

test('The published opponent and solution replay the same targeted run and selective grip break', async t => {
  const { puzzle, input, capture, record, cards, pay } = encounter()
  const move = pay([cards[1], cards[2]])
  const edit = puzzleAuthorPlay({ ...input, stop: 1 }).offer!
  assert.deepEqual(edit.options.find(o => o.key === edit.selected)?.move, move)
  const after = capture().view
  assert.deepEqual(after.runner.discard.map(c => c.uid), [cards[1], cards[2]])
  assert.deepEqual(broken(after), [true, false, true])
  assert.equal(after.rig[0].counters?.virus, 0)
  record(after.actions.find(a => a.kind === 'continue')!.key)
  record(capture().view.actions.find(a => a.kind === 'end-turn')!.key)
  let r = puzzleAuthorPlay(input)
  for (const kind of ['continue', 'advance', 'score']) {
    const key = r.view.actions.find(a => a.kind === kind && (kind !== 'advance' || a.id === 'offworld_office'))!.key
    r = puzzleAuthorPlay({ ...input, action: { key } })
    puzzle.moves = r.moves
  }
  assert(r.verified)
  const solution = puzzleSolution(validateDraft(JSON.parse(JSON.stringify(puzzle))))
  assert.equal(solution.views.at(-1)?.winner, 'corp')
  assert(solution.views.some(v => v.run?.server === 'hq' && broken(v)?.[2]))
  assert(!JSON.stringify(solution.moves).includes('gripBreak'))

  const { peer } = await localServer(t)
  const owner = await peer('author')
  const player = await peer('solver')
  const { id: draft, revision } = await owner.send('savePuzzleDraft', { puzzle })
  const { publication } = await owner.send('publishPuzzle', { draft, revision, visibility: 'link' })
  const match = await player.send('solo', { puzzle: publication.id, puzzleKey: publication.key })
  const game = session(match)
  for (let i = 0; i < 200; i++) {
    const { view, botError } = await game.watch(player)
    assert.equal(botError, undefined)
    if (view.decision === 'corp') {
      assert.deepEqual(view.runner.discard.map(c => c.id), ['sure_gamble', 'creative_commission', 'jailbreak'])
      assert.equal(view.rig[0].counters?.virus ?? 0, 0)
      assert.equal(view.runner.tags, 0)
      return
    }
    await new Promise(resolve => setTimeout(resolve, 25))
  }
  assert.fail('Runner did not finish the scripted turn')
})

test('A Runner script in a Corp puzzle can host one specific Archives copy and decline the others', () => {
  const { puzzle, capture, record } = opening()
  puzzle.clicks = 2
  puzzle.rig = ['cupellation']
  puzzle.corp.discard = ['ice_wall', 'ice_wall', 'hedge_fund']
  record(capture().view.actions.find(a => a.kind === 'run' && a.server === 'archives')!.key)
  if (!capture().view.actions.some(a => a.archives)) record(capture().view.actions.find(a => a.kind === 'continue')!.key)
  const v = capture().view
  const copies = v.actions.filter(a => a.id === 'ice_wall' && a.archives)
  record(copies[0].key, { archives: { quote: v.archivesQuote!,
    picks: [{ key: copies[0].key }, { key: copies[1].key, source: v.rig[0].uid }],
  } })
  const draft = validateDraft(JSON.parse(JSON.stringify(puzzle)))
  const { view } = puzzleAuthorPlay({ puzzle: draft, mode: 'record', capture: true })
  assert.equal(view.runner.credits, v.runner.credits - 1)
  assert.equal(view.rig[0].hosted![0].uid, copies[1].card)
  assert.ok(view.corp.discard.some(c => c.uid === copies[0].card))
})
