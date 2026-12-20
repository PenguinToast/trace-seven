import test from 'node:test'
import assert from 'node:assert/strict'
import { Match } from '../../engine.ts'
import { breakers, blockedBreaks } from '../../engine/breakers.ts'
import { cardMention, cardName, english } from '../../engine/messages.ts'
import { cardAbilities, windowRez } from '../../engine/actions.ts'
import { packBoard } from '../../engine/playback.ts'
import { needCredits, needPriority } from '../../engine/requirements.ts'
import { sample } from '../../puzzles/starters.ts'
import { puzzleDecks, puzzleSeed } from '../../puzzles/setup.ts'
import { add, agenda, fixture, identity, install, live, run, start, step } from '../rulings/corpRulingsHelpers.ts'
import { reopen } from './restore.ts'

test('A discounted basic trash can be unaffordable while the access tool remains legal and owes the same grip tax', () => {
  const g = fixture()
  const card = live(g, 'daniela_jorge_inacio', 'rd')
  install(g, 'demolisher')
  install(g, 'gourmand')
  g.runner.credits = 0
  const access = g.access(card).next()
  assert(!access.done)
  const d = access.value
  assert.deepEqual(d.options.map(o => o.accessSource ?? o.access), ['leave', 'gourmand'])
  assert.equal(d.blockedAccess![0].access, 'trash')
  assert.equal(english(d.blockedAccess![0].terms.cost!), '1₡ · return 2 random cards')
  assert.match(d.options[1].label, /Trash Gourmand.*return 2 random cards/)
})

test('Petty Cash explains its actual price and first-action restriction privately, in HQ and Archives after restore', () => {
  const p = sample('corp', x => x)
  p.corp.hand = ['petty_cash']
  p.corp.discard = ['petty_cash']
  p.corp.credits = 2
  p.clicks = 3
  const { corp, runner } = puzzleDecks(p)
  const open = () => new Match(puzzleSeed(p), corp, runner, undefined, p, true)
  const game = open()
  for (const g of [game, reopen(game)]) {
    const copies = [g.corp.hand[0], g.corp.discard[0]]
    const v = g.project('corp')
    for (const { uid } of copies) {
      assert(!v.actions.some(a => a.card === uid))
      const blocked = v.unavailable![uid]
      assert.equal(blocked.length, 1)
      assert.deepEqual(blocked[0].reason, needCredits(3, 2))
      assert.match(english(blocked[0].terms.cost!), /3₡/)
      assert(!('key' in blocked[0]))
      assert(!g.project('runner').unavailable?.[uid])
    }
    assert(!g.project('spectator').unavailable)
    assert(!g.project('omni').unavailable)
    assert(!Object.hasOwn(packBoard(v), 'unavailable'))
    step(g, 'credit')
    const after = g.project('corp')
    assert.equal(after.corp.credits, 3)
    for (const { uid } of copies) {
      assert(!after.actions.some(a => a.card === uid))
      assert.match(english(after.unavailable![uid][0].reason), /not finished an action/)
    }
  }
  p.corp.credits = 3
  const ready = open().project('corp')
  for (const { uid } of [ready.corp.hand[0], ready.corp.discard[0]]) {
    assert(ready.actions.some(a => a.card === uid))
    assert(!ready.unavailable?.[uid])
  }
})

test('HQ trash costs stack but only Sebastião’s share is an external surcharge', () => {
  const p = sample('corp', x => x)
  p.clicks = 3
  p.corp.scored = ['send_a_message']
  p.corp.credits = 1
  p.runner.identity = 'sebastiao_souza_pessoa_activist_organizer'
  p.runner.tags = 1
  p.rig = ['manuel_lattes_de_moura']
  const { corp, runner } = puzzleDecks(p)
  const game = new Match(puzzleSeed(p), corp, runner, undefined, p, true)
  for (const g of [game, reopen(game)]) {
    const resource = g.rig[0], id = g.runner.identity
    const poor = g.project('corp').unavailable![resource.uid].find(a => a.kind === 'trash-resource')!
    assert.deepEqual(poor.reason, needCredits(2, 1))
    step(g, 'credit')
    const v = g.project('corp')
    assert(!v.actions.some(a => a.kind === 'trash-resource'))
    const blocked = v.unavailable![resource.uid].find(a => a.kind === 'trash-resource')!
    assert.deepEqual(cardMention(blocked.reason, id.card), cardName(id))
    assert.match(english(blocked.terms.cost!), /Trash 2 from HQ/)
    step(g, 'draw')
    const trash = g.project('corp').actions.find(a => a.kind === 'trash-resource')!
    assert.equal(trash.trashFromHQ, 2)
    assert.deepEqual(cardMention(trash.costExplanation, id.card), cardName(id))
    assert.equal(cardMention(trash.costExplanation, resource.card), undefined)
    assert.match(english(trash.costExplanation!), /Trash 1 from HQ/)
    step(g, 'trash-resource', resource)
    const restored = reopen(g)
    for (const seat of ['corp', 'runner', 'spectator'] as const) {
      const paid = g.project(seat)
      const row = paid.logMessages!.at(-1)!
      const price = paid.boardReceipts!.find(r => r.kind === 'price')!
      assert.equal(price.at, paid.logCount)
      assert.match(row.raw, /Trash 2 from HQ/)
      assert.deepEqual(cardMention(row.message, resource.card), cardName(resource))
      assert.equal(cardMention(row.message, id.card), undefined)
      assert.equal(price.paid, 2)
      assert.deepEqual(price.parts, [], 'HQ cards do not change the credit price')
      assert.equal(english(price.extra!).match(/1 from HQ/g)?.length, 2)
      assert.deepEqual(cardMention(price.extra, id.card), cardMention(trash.costExplanation, id.card))
      assert.deepEqual(cardMention(price.extra, resource.card), cardName(resource))
      for (const card of g.corp.hand) assert.equal(cardMention(price.extra, card.card), undefined)
      assert.deepEqual(restored.project(seat).boardReceipts, paid.boardReceipts)
    }
    step(g, 'select')
    step(g, 'select')
    assert.equal(g.corp.credits, 0)
    assert.equal(g.corp.hand.length, 0)
    for (const seat of ['runner', 'spectator'] as const) {
      const { events } = g.project(seat)
      const hidden = events!.filter(e => e.kind === 'trash').filter(e => e.from === 'hq')
      assert.equal(hidden.length, 2)
      assert(hidden.every(e => !e.id && !e.uid))
    }
  }
})

test('A breaker can explain its blocked interface while retaining a legal pump', () => {
  const g = fixture()
  const blade = install(g, 'cleaver'), ice = live(g, 'palisade')
  const r = run(g)
  r.ice = ice
  r.server = ice.server!
  r.subs = g.subs(ice).map(s => ({ ...s, broken: false, fired: false }))
  g.runner.credits = 10
  const reasons = () => blockedBreaks(g, blade, 'encounter-ice').map(a => english(a.reason))
  const offers = () => breakers(g).filter(a => a.card === blade.uid)
  assert(offers().some(a => a.dynamic === 'pump'))
  assert(!offers().some(a => a.breakCount))
  assert(reasons().some(s => s.includes('Requires strength')))
  g.boost(blade, g.strength(ice))
  assert(offers().some(a => a.breakCount))
  assert.deepEqual(reasons(), [])
})

test('Spending the last virus unlocks a matching breaker and explains the exhausted tool on the same ice', () => {
  const g = fixture()
  g.active = 'runner'
  const ice = live(g, 'palisade', 'rd')
  const tide = install(g, 'rising_tide'), leech = install(g, 'leech'), decoder = install(g, 'unity')
  leech.counters.virus = 1
  start(g)
  g.runner.credits = 1
  g.apply('runner', g.project('runner').actions.find(a => a.kind === 'run' && a.server === 'rd')!.key)
  const before = g.project('runner')
  const blocked = before.unavailable![tide.uid].find(a => a.encounterBreak === ice.uid)!
  assert.equal(english(blocked.reason), 'Requires strength 2.')
  assert.equal(english(blocked.terms.cost!), '1₡')
  assert(!('key' in blocked))
  assert(!before.unavailable![decoder.uid].some(a => a.encounterBreak))
  assert(before.actions.some(a => a.card === tide.uid && a.dynamic === 'pump'))
  assert(!before.actions.some(a => a.card === tide.uid && a.dynamic === 'auto-pump-and-break'))
  step(g, 'ability', leech)
  const after = g.project('runner')
  assert(!after.unavailable?.[tide.uid]?.some(a => a.encounterBreak))
  assert(after.actions.some(a => a.card === tide.uid && a.dynamic === 'auto-pump-and-break' && a.creditCost === 1))
  assert(!after.actions.some(a => a.card === leech.uid))
  const spent = after.unavailable![leech.uid].find(a => a.encounterAbility === ice.uid)!
  assert.match(english(spent.reason), /virus counter/)
  assert(!('key' in spent))
  assert(!g.project('corp').unavailable?.[leech.uid])
  assert(!Object.hasOwn(packBoard(after), 'unavailable'))
})

test('Only strength and payment failures keep matching interfaces in the encounter', () => {
  const g = fixture(), ice = live(g, 'palisade', 'rd')
  const tools = ['atman', 'wyrm', 'corroder'].map(id => install(g, id))
  g.runner.credits = 0
  const r = run(g)
  r.ice = ice
  r.subs = g.subs(ice).map(s => ({ ...s, broken: false, fired: false }))
  for (const p of tools) {
    assert.equal(blockedBreaks(g, p, r.phase)[0].encounterBreak, ice.uid)
    assert(!blockedBreaks(g, p, 'closed').some(a => a.encounterBreak))
    assert(!blockedBreaks(g, p, r.phase, undefined, needPriority).some(a => a.encounterBreak))
    r.flags['noBreak' + p.uid] = 1
    assert(!blockedBreaks(g, p, r.phase).some(a => a.encounterBreak))
  }
})

test('Funding during an encounter can unlock two modes without suggesting abilities for a different ice subtype', () => {
  const g = fixture()
  g.active = 'runner'
  const ice = live(g, 'whitespace', 'rd')
  const cash = install(g, 'coalescence'), banner = install(g, 'banner'), tool = install(g, 'hyperbaric')
  start(g)
  cash.counters.power = 1
  g.runner.credits = 0
  g.apply('runner', g.project('runner').actions.find(a => a.kind === 'run' && a.server === 'rd')!.key)
  const before = g.project('runner')
  assert(before.unavailable![tool.uid].some(a => a.encounterAbility === ice.uid))
  assert(before.unavailable![tool.uid].some(a => a.encounterBreak === ice.uid))
  assert(!before.unavailable![banner.uid].some(a => a.encounterAbility))
  step(g, 'ability', cash)
  const after = g.project('runner')
  assert(after.unavailable![cash.uid].some(a => a.encounterAbility === ice.uid))
  assert(after.actions.some(a => a.card === tool.uid && a.dynamic === 'auto-pump-and-break'))
  assert.deepEqual(after.actions.find(a => a.card === tool.uid && a.dynamic === 'pump')!.quickAbility, { repeat: true })
})

test('After the other seat plays and passes, the final combined menu still explains paid plays as open', () => {
  const g = fixture()
  const spin = live(g, 'spin_doctor')
  const agenda = install(g, 'offworld_office', 'new')
  const lunch = install(g, 'no_free_lunch')
  start(g)
  const response = g.project('runner').responses!.find(a => a.card === lunch.uid)!
  g.apply('runner', response.key)
  for (const match of [g, reopen(g)]) {
    const v = match.project('corp')
    assert.equal(v.phase, 'action')
    assert.equal(v.window, undefined)
    assert(v.actions.some(a => a.card === spin.uid))
    assert(!v.unavailable?.[spin.uid])
    assert(v.unavailable![agenda.uid].some(a => a.kind === 'score' && english(a.reason).includes('advancement counters')))
  }
})

test('A suppressed ability names the visible attachment without revealing the unrezzed host to the other seat', () => {
  const g = fixture()
  const ice = install(g, 'ezam', 'rd')
  const hush = install(g, 'hush')
  assert.equal(hush.host, ice)
  start(g)
  const blocked = g.project('corp').unavailable![ice.uid]
  const swap = blocked.find(a => english(a.terms.effect) === 'Swap with another piece of ice')!
  assert.match(english(swap.reason), /Hush/)
  assert(!g.project('runner').unavailable?.[ice.uid])
})

test('A prepared response preserves the other mode and copy while the Corp holds priority', () => {
  const g = fixture()
  const copies = [install(g, 'no_free_lunch'), install(g, 'no_free_lunch')]
  g.apply('corp', 'stop/start-window/always')
  step(g, 'keep')
  step(g, 'keep')
  const gain = g.project('runner').prepare!.actions.find(a => a.card === copies[0].uid && a.abilityMode === 'gain')!
  g.applyTiming({ side: 'runner', settings: { prepared: gain.key } })
  for (const match of [g, reopen(g)]) {
    const v = match.project('runner')
    assert.equal(v.prepare!.actions.find(a => a.key === v.prepared)?.card, copies[0].uid)
    for (const { uid } of copies)
      assert.deepEqual(v.unavailable![uid].map(a => [a.abilityMode, english(a.reason)]), [
        ['gain', 'Requires priority in a paid ability window.'],
        ['remove-tag', 'The Runner must be tagged.'],
      ])
  }
})

test('While the Runner has priority, only the approached ice is waiting to rez, including after restore', () => {
  const g = fixture()
  g.active = 'runner'
  const here = install(g, 'ping', 'hq'), elsewhere = install(g, 'ping', 'rd')
  g.apply('runner', 'stop/approach-ice/always')
  start(g)
  g.apply('runner', g.project('runner').actions.find(a => a.kind === 'run' && a.server === 'hq')!.key)
  for (const match of [g, reopen(g)]) {
    const v = match.project('corp')
    assert.equal(v.decision, 'runner')
    const reason = (uid: string) => v.unavailable![uid].find(a => a.kind === 'rez')!.reason
    assert.deepEqual(reason(here.uid), needPriority)
    assert.equal(reason(elsewhere.uid).key, 'Only when the Runner approaches this ice.')
    assert(v.prepare!.actions.some(a => a.card === here.uid && a.kind === 'rez'))
    step(match, 'continue')
    assert(match.project('corp').actions.some(a => a.card === here.uid && a.kind === 'rez'))
  }
})

test('In a scoring window, a ready agenda needs priority and an unfinished one still needs advancement', () => {
  const g = fixture()
  const ready = install(g, 'offworld_office', 'new'), unfinished = install(g, 'offworld_office', 'new')
  ready.counters.advancement = 4
  g.apply('runner', 'stop/start-window/always')
  step(g, 'keep')
  step(g, 'keep')
  step(g, 'continue')
  const v = g.project('corp')
  assert.equal(v.decision, 'runner')
  const reason = (uid: string) => v.unavailable![uid].find(a => a.kind === 'score')!.reason
  assert.deepEqual(reason(ready.uid), needPriority)
  assert.match(english(reason(unfinished.uid)), /advancement/)
})

test('After the ice leaves play, its recorded encounter window uses movement rules for each mode', () => {
  const g = fixture()
  g.active = 'runner'
  const blade = install(g, 'cleaver'), crew = install(g, 'arruaceiras_crew')
  live(g, 'ping', 'hq')
  g.apply('runner', 'stop/encounter-ice/always')
  g.runner.credits = 12
  start(g)
  g.apply('runner', g.project('runner').actions.find(a => a.kind === 'run' && a.server === 'hq')!.key)
  for (const abilityMode of ['weaken', 'trash']) {
    const v = g.project('runner')
    g.apply('runner', v.actions.find(a => a.card === crew.uid && a.abilityMode === abilityMode)!.key)
  }
  for (const match of [g, reopen(g)]) {
    const v = match.project('runner')
    assert.equal(v.window, 'encounter-ice')
    assert.equal(match.run!.phase, 'movement')
    assert(!match.project('corp').prepare)
    assert(!v.actions.some(a => a.card === blade.uid && a.breakCount))
    assert.equal(v.unavailable![blade.uid].find(a => a.kind === 'break')!.reason.key, 'Only while encountering ice.')
  }
})

test('An install with a host discount keeps the choice of destination instead of promising the lowest price', () => {
  const g = fixture()
  install(g, 'hackerspace')
  const p = add(g, 'asmund_pudlat')
  start(g)
  const installAction = g.project('runner').unavailable![p.uid].find(a => a.kind === 'install')!
  assert.equal(english(installAction.terms.cost!), '1[click]')
  assert.equal(installAction.terms.detail!.key, 'Choose where to install')
})

test('MirrorMorph disables only the mode on the copy used earlier this turn, including after restore', () => {
  const g = fixture()
  identity(g, 'mirrormorph_endless_iteration')
  const first = live(g, 'working_prototype'), second = live(g, 'working_prototype')
  first.counters.power = second.counters.power = 6
  start(g)
  const gain = g.project('corp').actions.find(a => a.card === first.uid && a.abilityMode === 'gain')!
  g.apply('corp', gain.key)
  step(g, 'credit')
  step(g, 'draw')
  g.apply('corp', g.project('corp').actions.find(a => a.mode === 'action')!.key)
  for (const match of [g, reopen(g)]) {
    const v = match.project('corp')
    const modes = (uid: string) => v.actions.filter(a => a.card === uid).map(a => a.abilityMode)
    assert.deepEqual(modes(first.uid), ['return-resource'])
    assert.deepEqual(modes(second.uid), ['gain', 'return-resource'])
    const [blocked] = v.unavailable![first.uid]
    assert.equal(blocked.abilityMode, 'gain')
    assert.deepEqual(blocked.terms, gain.terms)
    assert.deepEqual(cardMention(blocked.reason, match.corp.identity.card), cardName(match.corp.identity))
    assert.match(english(blocked.reason), /Requires a different action this turn/)
    assert(!v.unavailable![second.uid])
    blocked.terms.cost = undefined
    assert.deepEqual(match.project('corp').unavailable![first.uid][0].terms, gain.terms)
  }
})

test('A lasting score lock names the scored agenda and survives restore without exposing the target', () => {
  const g = fixture()
  const luminal = agenda(g, 'luminal_transubstantiation')
  const target = agenda(g, 'offworld_office')
  start(g)
  step(g, 'score', luminal)
  for (const match of [g, reopen(g)]) {
    const v = match.project('corp')
    assert(!v.actions.some(a => a.card === target.uid && a.kind === 'score'))
    const score = v.unavailable![target.uid].find(a => a.kind === 'score')!
    assert.deepEqual(cardMention(score.reason, luminal.card), cardName(luminal))
    assert(!match.project('runner').unavailable?.[target.uid])
    assert(!JSON.stringify(match.project('runner').choices).includes(target.uid))
  }
})

test('The same external rez increase explains an available action and a failed credit check', () => {
  const g = fixture()
  const ward = install(g, 'fransofia_ward')
  const ice = install(g, 'palisade', 'rd')
  const r = run(g)
  r.ice = ice
  r.phase = 'approach-ice'
  const window = { phase: r.phase, rez: true }
  const offer = () => cardAbilities(g, 'corp', window).find(o => o.kind === 'rez' && o.card === ice.uid)
  g.corp.credits = 4
  const ready = offer()!
  assert.equal(ready.creditCost, 4)
  assert.deepEqual(cardMention(ready.costExplanation, ward.card), cardName(ward))
  assert.match(english(ready.costExplanation!), /1₡/)
  g.corp.credits = 3
  assert.equal(offer(), undefined)
  const { reason } = windowRez(g, ice, window)
  assert.deepEqual(cardMention(reason, ward.card), cardName(ward))
  assert.match(english(reason!), /1₡ short/)
  g.move(ward, 'discard')
  assert.equal(offer()!.costExplanation, undefined)
})
