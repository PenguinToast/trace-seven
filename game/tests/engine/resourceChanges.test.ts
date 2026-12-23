import { eventByNumber, eventNumber, eventPosition } from '../../engine/eventWindow.ts'
import { cardAlias, cardName, joinMessages, msg } from '../../engine/messages.ts'
import * as L from '../../engine/logMessages.ts'
import { Match } from '../../engine.ts'
import { packBoard } from '../../engine/playback.ts'
import { checkStoredBoard } from '../../engine/replayBoard.ts'
import { puzzleDecks, puzzleSeed } from '../../puzzles/setup.ts'
import { sample } from '../../puzzles/starters.ts'
import { checkActionLinks } from '../audit/paymentAudit.ts'
import { reopen } from './restore.ts'
import type { EventRef, View } from '../../types.ts'
import test from 'node:test'
import assert from 'node:assert/strict'
import {
  add, exercise, fixture, identity, idx, install, live, pass, standIn, start, step,
} from '../rulings/corpRulingsHelpers.ts'

// Match an expected public or seat-private caption, including when two
// payments have identical wording or the rolling window has advanced.
function at(view: View, line: string, first = false) {
  const i = first ? view.log.indexOf(line) : view.log.lastIndexOf(line)
  assert.notEqual(i, -1, line)
  return view.logCount! - view.log.length + i + 1
}

// Verify the accounting fields independently of the routing metadata.
function ledger(view: View) {
  return view.resources!.map(({ action, ...change }) => {
    if (typeof change.owner === 'number') {
      assert.ok(change.cause?.kind === 'event')
      const event = eventByNumber(view, change.cause.event)!
      assert.equal(event.at, change.owner)
      if (event.action) assert.deepEqual(action, event.action)
      delete change.cause
    }
    return change
  })
}

test('HQ costs and the direct result retain the seat-local payment across AU Co. triggers and restore', () => {
  const p = sample('corp', x => x)
  p.clicks = 3
  p.corp.identity = 'au_co_the_gold_standard_in_clones'
  p.corp.scored = ['send_a_message']
  p.corp.hand = ['petty_cash', 'hedge_fund']
  p.runner.identity = 'sebastiao_souza_pessoa_activist_organizer'
  p.runner.tags = 1
  p.rig = ['manuel_lattes_de_moura']
  const { corp, runner } = puzzleDecks(p)
  const game = new Match(puzzleSeed(p), corp, runner, undefined, p, true)
  game.log(L.corp(L.card(game.corp.hand[0])), 'corp')
  step(game, 'trash-resource')
  const paid = game.frame()
  assert.notEqual(paid.corp.logCount, paid.runner.logCount)
  step(game, 'select')
  for (const g of [game, reopen(game)]) {
    step(g, 'select')
    assert.equal(g.corp.identity.counters.power, 2)
    for (const seat of ['corp', 'runner', 'omni', 'spectator'] as const) {
      const owner = paid[seat]!.logCount!
      const view = g.project(seat)
      const trash = view.events!.filter(e => e.kind === 'trash')
      checkActionLinks(view.logMessages!, trash)
      assert.throws(() => checkActionLinks(view.logMessages!, trash.slice(1)), /Missing or duplicate action link/)
      assert.throws(() => checkActionLinks(view.logMessages!, trash.map(e =>
        e.role === 'result' ? { ...e, id: 'petty_cash' } : e)), /Wrong result/)
      assert.deepEqual(trash.map(e => [e.owner, e.role]), [[owner, 'cost'], [owner, 'cost'], [owner, 'result']])
      assert.ok(trash[1].at > trash[0].at + 1, 'AU Co. resolved between the two selections')
      if (seat === 'corp' || seat === 'omni') assert.deepEqual(trash.slice(0, 2).map(e => e.id), p.corp.hand)
      else assert.ok(trash.slice(0, 2).every(e => !e.id && !e.uid))
      assert.equal(trash[2].id, 'manuel_lattes_de_moura')
    }
  }
})

test('Trashing a host claims the target resource only, even when its hosted card is also an installed resource', () => {
  const p = sample('corp', x => x)
  p.runner.tags = 1
  p.rig = [{ id: 'hackerspace', hosted: ['the_artist'] }]
  const { corp, runner } = puzzleDecks(p)
  const g = new Match(puzzleSeed(p), corp, runner, undefined, p)
  step(g, 'trash-resource', g.rig[0])
  const view = g.project('runner')
  const [host, child] = view.events!.filter(e => e.kind === 'trash')
  assert.equal(host.id, 'hackerspace')
  assert.equal(host.role, 'result')
  assert.equal(host.owner, view.resources!.find(r => r.reason === 'paid')!.owner)
  assert.equal(child.id, 'the_artist')
  assert.equal(child.role, undefined)
  assert.equal(child.owner, undefined)
  assert.deepEqual(view.logMessages!.at(-1)?.cause, { kind: 'entry', at: host.at })
})

test('Manegarm charges only the selected cost and names the outcome before the breach for every viewer', () => {
  for (const [choice, clicks, credits, receipt] of [
    ['click', 2, 0, 'runner spends 2 clicks · Manegarm Skunkworks'],
    ['pay', 0, 5, 'runner pays 5 credits · Manegarm Skunkworks'],
    ['end', 0, 0, 'Manegarm Skunkworks ends the run'],
  ] as const) {
    const g = fixture(true)
    const toll = live(g, 'manegarm_skunkworks')
    g.active = 'runner'
    g.runner.clicks = 3
    g.runner.credits = 7
    exercise(g.makeRun(toll.server!), d => {
      const i = d.options.findIndex(o => o.mode === choice)
      return d.focus === toll && i >= 0 ? i : pass(d)
    })
    assert.equal(g.runner.clicks, 3 - clicks)
    assert.equal(g.runner.credits, 7 - credits)
    for (const seat of ['corp', 'runner', 'spectator', 'omni'] as const) {
      const { log } = g.project(seat)
      const start = log.indexOf('Runner runs Server 1')
      const stop = log.findIndex(line => line.startsWith('Successful run'))
      assert.ok(start >= 0)
      assert.equal(stop === -1, choice === 'end')
      assert.deepEqual(log.slice(start + 1, stop < 0 ? undefined : stop), [receipt])
    }
  }
})

test('Thule combines both resources in one receipt only when the Runner buys out of core damage', () => {
  for (const accept of [true, false]) {
    const g = fixture(true)
    g.active = 'runner'
    const thule = identity(g, 'thule_subsea_safety_below')
    g.runner.clicks = 2
    const before = g.runner.credits
    exercise(g.access(add(g, 'offworld_office', 'deck')), d =>
      d.focus === thule ? d.options.findIndex(o => o.answer === accept) : pass(d))
    assert.equal(g.runner.clicks, accept ? 1 : 2)
    assert.equal(g.runner.credits, before - (accept ? 2 : 0))
    const log = g.project('spectator').log
    assert.deepEqual(log.filter(s => /runner (pays|spends)/.test(s)),
      accept ? ['runner spends 1 click and 2 credits to avoid 1 core damage · ' + thule.card.title] : [])
    assert.equal(log.some(s => s.startsWith('Runner suffers 1 core damage')), !accept)
  }
})

test('M.I.C. distinguishes an accepted demand from losing the last available click', () => {
  for (const demand of [true, false]) {
    const g = fixture()
    g.active = 'runner'
    g.runner.clicks = 1
    if (demand) g.apply('corp', 'windows')
    const ice = live(g, 'm_i_c', 'hq')
    exercise(g.makeRun('hq'), d => {
      if (demand && d.side === 'corp' && idx(d, ice) >= 0) return idx(d, ice)
      return idx(d, 'Spend 1 click') >= 0 ? idx(d, 'Spend 1 click') : pass(d)
    })
    assert.equal(g.runner.clicks, 0)
    const { log } = g.project('runner')
    assert.deepEqual(log.filter(line => /^runner (loses|spends) /.test(line)),
      ['runner ' + (demand ? 'spends' : 'loses') + ' 1 click · M.I.C.'])
  }
})

test('A full break explains each actual Makler cost before its once-per-turn refund', () => {
  const g = fixture(true)
  g.active = 'runner'
  const ice = live(g, 'palisade')
  install(g, 'makler')
  g.runner.credits = 8
  for (const first of [true, false]) {
    const before = g.runner.credits
    exercise(g.makeRun(ice.server!), d => {
      const i = idx(d, /^Fully break/)
      return i >= 0 ? i : pass(d)
    })
    assert.equal(g.runner.credits, before - (first ? 3 : 4))
    for (const seat of ['runner', 'corp', 'spectator'] as const) {
      const view = g.project(seat)
      const { log } = view
      const boost = at(view, 'runner pays 2 credits for +2 strength · Makler')
      const hit = at(view, 'Makler breaks 1 subroutine · 2 credits')
      assert.deepEqual(view.resources!.slice(first ? -3 : -2).map(d => d.owner),
        [boost, hit, ...(first ? [at(view, 'runner gains 1 credit · Makler')] : [])])
      assert.deepEqual(log.slice(log.lastIndexOf('Encounter Palisade') + 1, log.lastIndexOf('Successful run on Server 1')), [
        'runner pays 2 credits for +2 strength · Makler',
        'Makler breaks 1 subroutine · 2 credits',
        ...(first ? ['runner gains 1 credit · Makler'] : []),
      ])
    }
  }
})

test('Run taxes belong to the charging copy even when a different card started the run', () => {
  const g = fixture(true)
  g.active = 'runner'
  live(g, 'cold_site_server', 'rd').counters.power = 2
  const toll = live(g, 'cold_site_server', 'hq')
  toll.counters.power = 2
  const run = install(g, 'beatriz_friere_gonzalez')
  start(g)
  step(g, 'ability', run)
  const source = ({ uid, id }: typeof run) => ({ uid, id })
  const first = g.project('spectator')
  assert.deepEqual(first.clickChanges, [{ side: 'runner', before: 4, amount: -2, source: source(run) }])
  g.apply('runner', g.project('runner').actions.find(a => a.answer)!.key)
  for (const seat of ['runner', 'corp', 'spectator', 'omni'] as const) {
    const view = g.project(seat)
    assert.equal(view.runner.clicks, 0)
    assert.equal(view.runSource?.uid, run.uid)
    assert.deepEqual(view.clickChanges, [{ side: 'runner', before: 2, amount: -2, source: source(toll) }])
  }
  assert.equal(first.clickChanges![0].source?.uid, run.uid)
})

test('Hidden cards cannot disclose a handle through a multi-click cost', () => {
  const g = fixture(true)
  const hidden = add(g, 'kakurenbo')
  g.changeClicks('corp', -3, hidden)
  assert.equal(g.project('runner').clickChanges, undefined)
  g.move(hidden, 'deck')
  g.move(hidden, 'other')
  assert.equal(g.project('spectator').clickChanges, undefined)
})

test('Hedge Fund reports both the cost and payout to both seats, once', () => {
  const g = fixture()
  const hedge = add(g, 'hedge_fund')
  start(g)
  step(g, 'play', hedge)
  const payout = g.project('runner')
  const play = payout.events!.find(e => e.kind === 'play')!.action!
  assert.equal(play.uid, hedge.uid)
  assert.deepEqual(payout.resources!.map(r => r.action), [play, play])
  assert.deepEqual(ledger(payout), [
    { owner: at(payout, 'corp plays Hedge Fund'), side: 'corp', kind: 'credits', reason: 'paid', amount: -5, source: 'Hedge Fund', sourceMessage: cardAlias('Hedge Fund'), sourceId: hedge.id },
    { owner: at(payout, 'corp gains 9 credits · Hedge Fund'), side: 'corp', kind: 'credits', amount: 9, source: 'Hedge Fund', sourceMessage: cardAlias('Hedge Fund'), sourceId: hedge.id },
  ])
  assert.deepEqual(g.project('corp').resources, payout.resources)
  assert.deepEqual(payout.log.filter(line => line.includes('gains 9 credits')), ['corp gains 9 credits · Hedge Fund'])
  step(g, 'credit')
  const credit = g.project('runner')
  assert.deepEqual(ledger(credit), [
    { owner: at(credit, 'corp gains 1 credit'), activation: 'credit', side: 'corp', kind: 'credits', amount: 1, source: 'Gain credit', sourceMessage: msg('Gain credit') },
  ])
  assert.deepEqual(reopen(g).project('runner').resources, credit.resources)
  assert.equal(payout.resources!.length, 2)
})

test('Paying Funhouse from three accounts identifies the ice, the bank and GameNET separately', () => {
  const g = fixture()
  const id = identity(g, 'gamenet_where_dreams_are_real')
  const ice = live(g, 'funhouse', 'rd')
  const bank = install(g, 'cezve')
  g.active = 'runner'
  g.corp.badPub = 1
  start(g)
  const choose = (label: string) =>
    g.apply('runner', g.project('runner').actions.find(a => a.label === label)!.key)
  choose('Run R&D')
  const opened = g.project('runner')
  assert.deepEqual(ledger(opened), [
    { owner: at(opened, 'Runner runs R&D'), side: 'runner', kind: 'runCredits', amount: 1, source: 'Bad publicity', sourceMessage: msg('Bad publicity') },
  ])
  choose('Take 1 tag')
  const tagged = g.project('runner')
  assert.deepEqual(ledger(tagged), [
    { owner: at(tagged, 'Runner takes 1 tag · Funhouse'), side: 'runner', kind: 'tags', amount: 1, source: 'Funhouse', sourceMessage: cardAlias('Funhouse'), sourceId: 'funhouse', sourceUid: ice.uid },
  ])
  step(g, 'continue')
  choose('Pay 4 credits')
  const view = g.project('corp')
  const changes = ledger(view)
  const paid = at(view, 'runner pays 4 credits to avoid 1 tag · Funhouse · 1 from run credits · 2 from Cezve · 1 from pool')
  assert.deepEqual(changes.filter(e => e.side === 'runner'), [
    { owner: paid, side: 'runner', kind: 'runCredits', reason: 'paid', amount: -1, source: 'Funhouse', sourceMessage: cardAlias('Funhouse'), sourceId: 'funhouse' },
    { owner: paid, side: 'runner', kind: 'storedCredits', reason: 'paid', amount: -2, source: 'Funhouse', sourceMessage: cardAlias('Funhouse'), sourceId: 'funhouse', bank: bank.card.title, bankMessage: cardName(bank), bankUid: bank.uid },
    { owner: paid, side: 'runner', kind: 'credits', reason: 'paid', amount: -1, source: 'Funhouse', sourceMessage: cardAlias('Funhouse'), sourceId: 'funhouse' },
  ])
  assert.deepEqual(changes.filter(e => e.side === 'corp'), [
    { owner: at(view, 'corp gains 1 credit · ' + id.card.title), side: 'corp', kind: 'credits', amount: 1, source: id.card.title, sourceMessage: cardName(id), sourceId: id.id, identity: id.id },
  ])
  assert.ok(g.project('runner').log.includes('corp gains 1 credit · ' + id.card.title))
  assert.equal(g.runner.tags, 1)
  const empty = packBoard(view).rig.find(card => card.uid === bank.uid)!
  assert.equal(empty.counters?.credit, 0)
  assert.equal(empty.recurringCredit, true)
})

test('Recurring credit markers follow the visible bank, including variable and borrowed abilities', () => {
  const g = fixture(true)
  identity(g, 'whizzard_master_gamer')
  exercise(g.play(add(g, 'net_celebrity')))
  const fenris = add(g, 'dj_fenris')
  exercise(g.install(fenris, undefined, Infinity), d => idx(d, /Smoke/))
  const savings = install(g, 'telework_contract')
  const studio = live(g, 'full_immersion_recstudio')
  const police = install(g, 'net_police', 'host/' + studio.uid)
  const seats = ['corp', 'runner', 'omni', 'spectator'] as const
  const hosted = (v: View) => v.servers.flatMap(s => s.root).find(f => f.uid === studio.uid)!.hosted![0]
  for (const seat of seats) assert.equal(hosted(g.project(seat)).recurringCredit, undefined)
  exercise(g.rez(police, Infinity))
  for (const seat of seats) {
    const v = g.project(seat)
    assert.equal(hosted(v).recurringCredit, true)
    assert.equal(v.runner.identity.recurringCredit, true)
    assert.equal(v.runner.other.find(f => f.id === 'net_celebrity')!.recurringCredit, true)
    const host = v.rig.find(f => f.uid === fenris.uid)!
    assert.equal(host.recurringCredit, true)
    assert.equal(host.stealthCredit, undefined)
    assert.equal(host.hosted![0].recurringCredit, undefined)
    assert.equal(host.hosted![0].stealthCredit, undefined)
    assert.equal(v.rig.find(f => f.uid === savings.uid)!.recurringCredit, undefined)
    checkStoredBoard({ ...packBoard(v), actions: [] })
  }
})

test('Whitespace only reports credits actually lost, separately from unused run credits expiring', () => {
  const g = fixture()
  live(g, 'whitespace', 'rd')
  g.corp.badPub = 2
  g.runner.credits = 1
  exercise(g.makeRun('rd'), pass)
  const view = g.project('runner')
  assert.deepEqual(ledger(view), [
    { owner: at(view, 'Runner runs R&D'), side: 'runner', kind: 'runCredits', amount: 2, source: 'Bad publicity', sourceMessage: msg('Bad publicity') },
    { owner: at(view, 'runner loses 1 credit · Whitespace'), side: 'runner', kind: 'credits', amount: -1, source: 'Whitespace', sourceMessage: cardAlias('Whitespace'), sourceId: 'whitespace' },
    { owner: at(view, 'Whitespace ends the run'), side: 'runner', kind: 'runCredits', amount: -2, source: 'Run ends', sourceMessage: msg('Run ends'), reason: 'expired' },
  ])
  assert.ok(g.project('runner').log.includes('runner loses 1 credit · Whitespace'))
})

test('The cost to run HQ names both cards imposing it and excludes taxes on other servers', () => {
  const g = fixture()
  const id = identity(g, 'earth_station_sea_headquarters')
  const tax = live(g, 'reduced_service', 'hq')
  tax.counters.power = 1
  live(g, 'cold_site_server', 'rd').counters.power = 1
  g.active = 'runner'
  start(g)
  const hq = g.project('runner').actions.find(a => a.kind === 'run' && a.server === 'hq')!
  g.apply('runner', hq.key)
  const view = g.project('runner')
  const cost = at(view, 'runner pays 3 credits to run · ' + id.card.title + ' · ' + tax.card.title)
  assert.deepEqual(ledger(view), [
    { owner: cost, side: 'runner', kind: 'credits', reason: 'paid', amount: -3, source: id.card.title + ' + ' + tax.card.title, sourceMessage: joinMessages([cardName(id), cardName(tax)], ' + ') },
  ])
})

test('Removing a tag separates the basic action from Valentina’s triggered refund', () => {
  const g = fixture()
  const valentina = install(g, 'valentina_ferreira_carvalho')
  g.runner.tags = 1
  g.active = 'runner'
  start(g)
  step(g, 'remove-tag')
  const view = g.project('corp')
  const removed = at(view, 'Runner removes 1 tag · 1 click and 2 credits')
  assert.deepEqual(ledger(view), [
    { owner: removed, side: 'runner', kind: 'credits', reason: 'paid', amount: -2, source: 'Remove tag', sourceMessage: msg('Remove tag') },
    { owner: removed, side: 'runner', kind: 'tags', amount: -1, source: 'Remove tag', sourceMessage: msg('Remove tag') },
    { owner: at(view, 'runner gains 1 credit · ' + valentina.card.title), side: 'runner', kind: 'credits', amount: 1, source: valentina.card.title, sourceMessage: cardName(valentina), sourceId: valentina.id, sourceUid: valentina.uid },
  ])
  assert.ok(g.project('runner').log.includes('runner gains 1 credit · ' + valentina.card.title))
})

test('A tag prevention payment keeps its source and only surviving tags count', t => {
  const g = fixture()
  const op = add(g, 'oppo_research')
  const id = g.runner.identity
  standIn(t, id, {
    on: { beforeTag: function* (game) {
      yield* game.fund('runner', 1)
      game.flags.incomingTags--
    } },
  })
  exercise(g.operation(op, 0), pass)
  exercise(g.tag(1), pass)
  const view = g.project('runner')
  const paid = 'runner pays 1 credit · ' + id.card.title
  assert.notEqual(at(view, paid, true), at(view, paid))
  assert.deepEqual(ledger(view), [
    { owner: at(view, paid, true), side: 'runner', kind: 'credits', reason: 'paid', amount: -1, source: id.card.title, sourceMessage: cardName(id), sourceId: id.id, identity: id.id },
    { owner: at(view, 'Runner takes 1 tag · Oppo Research'), side: 'runner', kind: 'tags', amount: 1, source: op.card.title, sourceMessage: cardName(op), sourceId: op.id },
    { owner: at(view, paid), side: 'runner', kind: 'credits', reason: 'paid', amount: -1, source: id.card.title, sourceMessage: cardName(id), sourceId: id.id, identity: id.id },
  ])
})

test('The last Telework Contract withdrawal survives the card leaving the rig', () => {
  const g = fixture()
  const p = install(g, 'telework_contract')
  const sourceUid = p.uid
  p.counters.credit = 3
  g.active = 'runner'
  start(g)
  step(g, 'ability', p)
  assert.equal(p.zone, 'discard')
  const view = g.project('corp')
  assert.deepEqual(reopen(g).project('corp').resources, view.resources)
  const payout = at(view, 'runner gains 3 credits · Telework Contract')
  // Both balances inherit the copy from this one gain. A restore must
  // preserve their roles even though the bank has already left play.
  const packed = packBoard(view)
  assert.ok(packed.resources!.every(r => r.owner === payout && !r.bankUid && !r.sourceUid))
  assert.deepEqual(ledger(view), [
    { owner: payout, side: 'runner', kind: 'storedCredits', amount: -3, source: p.card.title, sourceMessage: cardName(p), sourceId: p.id, bank: p.card.title, bankMessage: cardName(p), bankUid: sourceUid },
    { owner: payout, side: 'runner', kind: 'credits', amount: 3, source: p.card.title, sourceMessage: cardName(p), sourceId: p.id, sourceUid },
  ])
})

test('A private source cannot gain a public payout link by becoming visible during its effect', () => {
  const g = fixture(true)
  const hidden = install(g, 'regolith_mining_license', 'new')
  const before = g.project('spectator')
  exercise(g.controlled('corp', function* () {
    g.gain('corp', 2)
    hidden.faceup = true
    g.gain('corp', 1, hidden)
  }, hidden))
  for (const seat of ['spectator', 'runner'] as const) {
    const v = g.project(seat)
    assert.equal(v.corp.credits, before.corp.credits + 3)
    assert.deepEqual(v.resources?.map(r => [r.amount, r.source, r.sourceId, r.sourceUid]), [
      [2, 'Card ability', undefined, undefined], [1, 'Card ability', undefined, undefined],
    ])
    assert.ok(!v.log.some(line => line.includes(hidden.card.title)))
  }
})

test('The install fee for a second ice does not identify it, even when it came from faceup Archives', () => {
  const g = fixture(true)
  install(g, 'whitespace', 'rd')
  const ice = add(g, 'ping', 'discard')
  ice.faceup = true
  exercise(g.install(ice, 'rd'), pass)
  assert.equal(ice.faceup, false)
  for (const seat of ['runner', 'spectator'] as const) {
    const view = g.project(seat)
    assert.deepEqual(ledger(view), [
      { owner: at(view, 'Corp installs ice protecting R&D'), side: 'corp', kind: 'credits', reason: 'paid', amount: -1, source: 'Install', sourceMessage: msg('Install') },
    ])
  }
  const own = g.project('corp')
  assert.deepEqual(ledger(own), [
    { owner: at(own, 'Corp installs ice protecting R&D'), side: 'corp', kind: 'credits', reason: 'paid', amount: -1, source: ice.card.title, sourceMessage: cardName(ice), sourceId: ice.id },
  ])
})

function choose(g: Match, matches: (a: View['actions'][number]) => boolean) {
  const view = g.project(g.project('corp').decision)
  const action = view.actions.find(matches)
  assert.ok(action, view.prompt)
  g.apply(view.side, action.key)
}

test('A Synapse interrupt before rez hides the ice paying the tag and credit costs from the Runner', () => {
  const p = sample('runner', x => x)
  p.corp.identity = 'synapse_global_faster_than_thought'
  p.corp.hand = ['offworld_office']
  p.servers = [{ id: 'rd', ice: [{ id: 'piranhas', rezzed: false }] }]
  p.runner.tags = 1
  const { corp, runner } = puzzleDecks(p)
  const game = new Match(puzzleSeed(p), corp, runner, undefined, p, true)
  choose(game, a => a.kind === 'run' && a.server === 'rd')
  step(game, 'rez')
  choose(game, a => a.label === 'Remove 1 tag')
  for (const g of [game, reopen(game)]) {
    const ice = g.servers.find(s => s.id === 'rd')!.ice[0]
    assert.equal(ice.rezzed, false)
    const view = g.project('corp')
    assert.equal(view.focus!.id, p.corp.identity)
    const own = ledger(view)
    const card = { kind: 'card', id: ice.id }
    assert.deepEqual(own, [
      { owner: 'payment', side: 'corp', kind: 'credits', reason: 'paid', amount: -5, cause: card, source: ice.card.title, sourceMessage: cardName(ice), sourceId: ice.id },
      { owner: at(view, 'Corp removes 1 tag to rez ice'), side: 'runner', kind: 'tags', amount: -1, source: ice.card.title, sourceMessage: cardName(ice), sourceId: ice.id },
    ])
    assert.deepEqual(view.logMessages!.at(-1)!.cause, card)
    const hidden = { kind: 'hidden' }
    for (const seat of ['runner', 'spectator'] as const) {
      const before = g.project(seat)
      assert.deepEqual(before.logMessages!.at(-1)!.cause, hidden)
      assert.deepEqual(ledger(before), own.map(({ sourceId, cause, ...e }) =>
        ({ ...e, source: 'Rez', sourceMessage: msg('Rez'), ...(cause && { cause: hidden }) })))
    }
    choose(g, a => a.mode === 'decline')
    assert.ok(ice.rezzed)
    for (const seat of ['runner', 'spectator'] as const)
      assert.deepEqual(g.project(seat).logMessages!.find(m => m.tagChange === 'loss')!.cause, hidden)
  }
})

test('Paying a steal cost before a Shackleton interrupt keeps the R&D access private from the Corp', () => {
  const p = sample('runner', x => x)
  p.corp.deck = ['bellona', 'hedge_fund']
  p.servers = [{ id: 'rd', root: [{ id: 'shackleton_grid', rezzed: true }] }]
  const { corp, runner } = puzzleDecks(p)
  const game = new Match(puzzleSeed(p), corp, runner, undefined, p, true)
  game.corp.badPub = 1
  choose(game, a => a.kind === 'run' && a.server === 'rd')
  step(game, 'continue')
  choose(game, a => a.label === 'Next card from R&D')
  choose(game, a => a.access === 'steal')
  const { funding } = game.project('runner')
  assert.equal(funding!.warning, 'shackleton_grid')
  assert.equal(funding!.sources[0].suggested, 0)
  choose(game, a => a.mode === 1)
  for (const g of [game, reopen(game)]) {
    const agenda = g.corp.deck[0]
    assert.equal(g.project('corp').focus!.id, 'shackleton_grid')
    assert.equal(agenda.zone, 'deck')
    const view = g.project('runner')
    const paid = at(view, 'runner pays 5 credits to steal · Bellona · 1 from run credits · 4 from pool')
    const own = ledger(view)
    assert.deepEqual(own, [
      { owner: paid, side: 'runner', kind: 'runCredits', reason: 'paid', amount: -1, source: agenda.card.title, sourceMessage: cardName(agenda), sourceId: agenda.id },
      { owner: paid, side: 'runner', kind: 'credits', reason: 'paid', amount: -4, source: agenda.card.title, sourceMessage: cardName(agenda), sourceId: agenda.id },
    ])
    const corp = g.project('corp')
    const publicCost = at(corp, 'runner pays 5 credits on access · 1 from run credits · 4 from pool')
    assert.notEqual(publicCost, paid)
    assert.deepEqual(ledger(corp), own.map(({ sourceId, ...e }) => ({
      ...e, owner: publicCost, source: 'Access', sourceMessage: msg('Access'),
    })))
    const seats = ['runner', 'corp', 'spectator', 'omni'] as const
    for (const seat of seats) {
      const detail = seat === 'runner' || seat === 'omni' ? 'to steal · Bellona' : 'on access'
      const perspective = g.project(seat)
      const { log, logMessages } = perspective
      const [a, b] = perspective.resources!
      assert.deepEqual(a.cause, b.cause)
      assert.ok(a.cause?.kind === 'event')
      const payment = eventByNumber(perspective, a.cause.event)
      assert.ok(payment?.kind === 'effect' && payment.type === 'payment')
      assert.equal(payment.action, undefined)
      assert.deepEqual(payment.cause, detail === 'on access' ? { kind: 'hidden' } : { kind: 'card', id: agenda.id })
      assert.ok(log.includes('runner pays 5 credits ' + detail + ' · 1 from run credits · 4 from pool'))
      if (detail === 'on access') assert.doesNotMatch(JSON.stringify(logMessages), /bellona|steal/i)
      assert.deepEqual(logMessages!.at(-1)!.cause, detail === 'on access'
        ? { kind: 'hidden' } : { kind: 'card', id: agenda.id })
    }
    choose(g, a => a.answer === false)
    assert.equal(agenda.zone, 'scored')
    for (const seat of ['corp', 'spectator'] as const)
      assert.deepEqual(g.project(seat).logMessages!.find(m => m.raw.includes('on access'))!.cause, { kind: 'hidden' })
  }
})

test('An advance records the account the Corp actually chose, without naming the target', t => {
  const g = fixture()
  const target = install(g, 'offworld_office', 'new')
  const bank = live(g, 'regolith_mining_license')
  standIn(t, bank, { creditFor: (_g, _p, purpose) => purpose === 'advance' })
  start(g)
  g.manualFunding.corp = true
  const credits = bank.counters.credit
  const advance = (n: number) => {
    step(g, 'advance', target)
    assert.equal(g.project('runner').advancements, undefined)
    const pay = g.project('corp').actions.find(a => a.mode === n)!
    g.apply('corp', pay.key)
    return g.project('runner').advancements
  }
  assert.deepEqual(advance(0), [{ uid: target.uid, amount: 1, source: 'pool' }])
  assert.deepEqual(advance(1), [{ uid: target.uid, amount: 1, source: { uid: bank.uid, id: bank.id } }])
  assert.equal(target.counters.advancement, 2)
  assert.equal(bank.counters.credit, credits - 1)
})

test('Seamless Launch reports the played copy and both counters only after target selection', () => {
  const g = fixture()
  const target = install(g, 'urtica_cipher', 'new')
  install(g, 'offworld_office', 'new')
  add(g, 'seamless_launch', 'discard')
  const op = add(g, 'seamless_launch')
  start(g)
  step(g, 'play', op)
  assert.equal(g.project('runner').advancements, undefined)
  step(g, 'select', target)
  assert.equal(op.zone, 'discard')
  assert.equal(target.counters.advancement, 2)
  const expected = [{ uid: target.uid, amount: 2, source: { uid: op.uid, id: op.id } }]
  assert.deepEqual(g.project('corp').advancements, expected)
  assert.deepEqual(g.project('runner').advancements, expected)
  step(g, 'credit')
  assert.equal(g.project('runner').advancements, undefined)
})

test('Hearts and Minds distinguishes a hidden donor from its own bonus placement', () => {
  const g = fixture()
  const hearts = live(g, 'hearts_and_minds')
  const donor = install(g, 'offworld_office', 'new')
  const target = install(g, 'urtica_cipher', 'new')
  donor.counters.advancement = 1
  exercise(g.emit('turnStart'), d => idx(d, target) >= 0 ? idx(d, target) : idx(d, donor))
  assert.equal(target.counters.advancement, 2)
  assert.equal(donor.counters.advancement, 0)
  const bonus = { uid: target.uid, amount: 1, source: { uid: hearts.uid, id: hearts.id } }
  assert.deepEqual(g.project('runner').advancements, [
    { uid: target.uid, amount: 1, source: { uid: donor.uid } }, bonus,
  ])
  assert.deepEqual(g.project('corp').advancements, [
    { uid: target.uid, amount: 1, source: { uid: donor.uid, id: donor.id } }, bonus,
  ])
  const view = g.project('runner')
  const transferred = view.boardReceipts!.filter(r => r.kind === 'counter' && r.counter === 'advancement')
  assert.equal(transferred[0].action?.id, 'hearts_and_minds')
  assert.deepEqual(transferred.filter(r => r.at === transferred[0].at), [
    { kind: 'counter', uid: target.uid, counter: 'advancement', amount: 1, at: transferred[0].at, event: transferred[0].event, action: transferred[0].action },
    { kind: 'counter', uid: donor.uid, counter: 'advancement', amount: -1, at: transferred[0].at, event: transferred[0].event, action: transferred[0].action },
  ])
  assert.ok(!JSON.stringify(view.logMessages).includes(donor.id))
})

test('clearing virus counters on unrezzed ice identifies the operation without disclosing the ice', () => {
  const p = sample('corp', x => x)
  p.corp.hand = ['business_as_usual']
  p.rig = []
  p.servers = [{ id: 'rd', ice: [{ id: 'sandstone', rezzed: false, counters: { virus: 2 } }] }]
  const { corp, runner } = puzzleDecks(p)
  const game = new Match(puzzleSeed(p), corp, runner, undefined, p, true)
  const op = game.corp.hand[0], ice = game.servers.find(s => s.id === 'rd')!.ice[0]
  step(game, 'play', op)
  for (const g of [game, reopen(game)]) {
    choose(g, a => a.mode === 'remove-virus')
    for (const seat of ['runner', 'spectator'] as const) {
      const view = g.project(seat)
      assert.deepEqual(view.boardReceipts, [
        { kind: 'counter', uid: ice.uid, counter: 'virus', amount: -2, at: view.logCount!, event: eventNumber(view, view.events!.findLast(e => e.kind === 'effect')!), action: view.events!.findLast(e => e.kind === 'play')!.action },
      ])
      const playAt = view.events!.find(e => e.kind === 'play' && e.uid === op.uid)!.at
      assert.deepEqual(view.logMessages!.at(-1)!.cause, { kind: 'card', id: op.id, uid: op.uid, playAt })
      assert.doesNotMatch(JSON.stringify(view.logMessages), /sandstone/i)
    }
  }
})

test('The Nihilist charges the chosen copy at each selection even across a cold restore', () => {
  const p = sample('corp', x => x)
  p.corp.identity = 'the_syndicate_profit_over_principle'
  p.runner.identity = 'the_catalyst_convention_breaker'
  p.rig = ['the_nihilist', { id: 'leech', counters: { virus: 2 } }, { id: 'pelangi', counters: { virus: 2 } }]
  const { corp, runner } = puzzleDecks(p)
  const game = new Match(puzzleSeed(p), corp, runner, undefined, { position: p, restore: () => {} }, true)
  step(game, 'credit')
  step(game, 'end-turn')
  choose(game, a => a.answer === true)
  step(game, 'select', game.rig[1])
  const first = game.frame()
  for (const g of [game, reopen(game)]) {
    for (const donor of [g.rig[1], g.rig[2]]) {
      if (donor === g.rig[2]) step(g, 'select', donor)
      assert.equal(donor.counters.virus, 1)
      for (const seat of ['runner', 'corp'] as const) {
        const view = g.project(seat)
        assert.deepEqual(view.boardReceipts, [
          { kind: 'counter', uid: donor.uid, counter: 'virus', amount: -1, at: view.logCount!, event: view.eventCount!, action: first[seat].events!.at(-1)!.action },
        ])
        assert.deepEqual(view.logMessages!.at(-1)!.cause, { kind: 'card', id: g.rig[0].id, uid: g.rig[0].uid })
      }
    }
    assert.equal(g.rig[0].counters.virus ?? 0, 0)
  }
})

test('Botulus pays once before the subroutine picker and does not pay again when it resumes', () => {
  const p = sample('runner', x => x)
  p.rig = []
  p.servers = [{ id: 'rd', ice: [{ id: 'tithe', hosted: [{ id: 'botulus', counters: { virus: 1 } }] }] }]
  const { corp, runner } = puzzleDecks(p)
  const game = new Match(puzzleSeed(p), corp, runner, undefined, p)
  choose(game, a => a.kind === 'run' && a.server === 'rd')
  const card = game.rig[0]
  step(game, 'ability', card)
  for (const g of [game, reopen(game)]) {
    const paid = g.project('runner')
    assert.deepEqual(paid.boardReceipts, [
      { kind: 'counter', uid: card.uid, counter: 'virus', amount: -1, at: paid.logCount!, event: paid.eventCount!, action: paid.events!.at(-1)!.action },
    ])
    step(g, 'choice')
    const after = g.project('runner')
    assert.ok(!after.boardReceipts?.some(r => r.kind === 'counter'))
    assert.ok(after.events!.some(e => e.kind === 'run' && e.break?.source.uid === card.uid))
    assert.equal(g.rig[0].counters.virus, 0)
  }
})

test('Propeller links each strength boost to exactly one spent power counter', () => {
  const p = sample('runner', x => x)
  p.rig = [{ id: 'propeller', counters: { power: 4 } }]
  p.servers = [{ id: 'rd', ice: ['maskirovka'] }]
  const { corp, runner } = puzzleDecks(p)
  const g = new Match(puzzleSeed(p), corp, runner, undefined, p)
  choose(g, a => a.kind === 'run' && a.server === 'rd')
  step(g, 'dynamic-ability', g.rig[0])
  const view = g.project('runner')
  const payments = view.boardReceipts!.flatMap(r => r.kind === 'counter' && r.uid === g.rig[0].uid && r.amount === -1
    ? [{ kind: 'event', event: r.event }] : [])
  assert.equal(payments.length, 2)
  assert.notEqual(payments[0].event, payments[1].event)
  const boosts = view.events!.filter(e => e.kind === 'run' && e.boost?.source === g.rig[0].uid)
  assert.deepEqual(boosts.map(e => e.cause), payments)
})

test('A single full break keeps identical boosts and separately funded breaks distinct from the refund', () => {
  const g = fixture(true)
  g.active = 'runner'
  live(g, 'karuna', 'rd')
  const breaker = install(g, 'bukhgalter')
  const bank = install(g, 'cezve')
  const toolkit = install(g, 'penumbral_toolkit')
  start(g)
  g.runner.credits = 0
  choose(g, a => a.kind === 'run' && a.server === 'rd')
  g.lookAtTop('runner', g.runner.deck.slice(0, 1))
  g.log(L.runner(L.msg('Pass priority')), 'runner')
  choose(g, a => a.dynamic === 'auto-pump-and-break')
  for (const viewer of ['corp', 'runner', 'omni', 'spectator'] as const) {
    const v = g.project(viewer)
    const changes = v.resources!
    assert.deepEqual(changes.map(c => [c.bankUid, c.amount]),
      [[bank.uid, -1], [bank.uid, -1], [toolkit.uid, -1], [toolkit.uid, -1], [undefined, 2]])
    const seen = new Set<EventRef>()
    for (const change of changes) {
      assert.ok(change.cause?.kind === 'event')
      const n = change.cause.event, event = eventByNumber(v, n)!
      seen.add(n)
      assert.equal(change.action?.uid, breaker.uid)
      assert.deepEqual(change.action, event.action)
      if (change.bankUid === toolkit.uid) {
        assert.ok(event.kind === 'run' && event.break)
        assert.ok(change.fundingEvent && eventPosition(v, change.fundingEvent)! < eventPosition(v, n)!)
        seen.add(change.fundingEvent)
        const funding = eventByNumber(v, change.fundingEvent)!
        assert.ok(funding.kind === 'effect' && funding.type === 'funding')
        assert.deepEqual(funding.action, event.action)
      } else {
        assert.ok(event.kind === 'effect' && event.type === (change.amount > 0 ? 'gain' : 'payment'))
        assert.equal(change.fundingEvent, undefined)
      }
    }
    assert.equal(seen.size, 7)
    assert.equal(new Set(changes.map(c => c.action!.key)).size, 5)
  }
})
