import test from 'node:test'
import assert from 'node:assert/strict'
import { cards, decks, fixedList, formats, validate } from '../../catalog.ts'
import { cardName } from '../../engine/messages.ts'
import { breakers } from '../../engine/breakers.ts'
import type { Match } from '../../engine.ts'
import type { Piece } from '../../engine/api.ts'
import { add, fixture, label, next, play, put, rez, run } from '../rulings/rigCases.ts'

const menu = (g: Match, p: Piece) =>
  breakers(g).filter(a => a.card === p.uid)

function pump(g: Match, p: Piece, fee: number, strength: number) {
  const before = g.strength(p), credits = g.runner.credits
  const action = menu(g, p).find(a => a.dynamic === 'pump')
  assert.ok(action, p.id)
  play(action.exec!())
  assert.equal(g.runner.credits, credits - fee, p.id)
  assert.equal(g.strength(p), before + strength, p.id)
}

function breakOne(g: Match, p: Piece, fee: number) {
  const before = g.runner.credits
  const action = menu(g, p).find(a => a.breakCount)
  assert.ok(action?.exec, p.id)
  play(action.breakSelected ? action.breakSelected([0]) : action.exec())
  assert.ok(g.run!.subs[0].broken)
  assert.equal(g.runner.credits, before - fee, p.id)
}

test('Both introductory identities are confined to the fixed starter lists', () => {
  for (const side of ['corp', 'runner']) {
    const deck = decks['starter-' + side]
    assert.deepEqual(validate(deck), [])
    assert.deepEqual(validate(decks['boosted-' + side]), [])
    for (const format of Object.keys(formats).filter(f => !fixedList(f)))
      assert.ok(validate({ ...deck, format }).some(e => e.startsWith(cards[deck.identity].title + ' is ineligible')), format)
  }
  const edited = structuredClone(decks['starter-runner'])
  edited.cards.mayfly--
  assert.match(validate(edited).join(), /exact NSG list/)
})

test('Dewi flips for a credit with full memory and flips back to draw only with free memory', () => {
  const g = fixture(undefined, 'dewi_subrotoputri_pedagogical_dhalang')
  const flip = () => play(g.makeRun('hq'), d => d.prompt?.startsWith('Flip Dewi') ? label(d, /^Yes/) : next(d))
  const face = () => g.project('runner').runner.identity.face ?? 0
  for (let i = 0; i < 3; i++) put(g, 'unity')
  flip()
  assert.equal(face(), 0)
  const fourth = put(g, 'cleaver')
  flip()
  assert.equal(face(), 1)
  assert.equal(g.runner.credits, 31)
  flip()
  assert.equal(face(), 1)
  play(g.trash(fourth))
  flip()
  assert.equal(face(), 0)
  assert.equal(g.runner.credits, 31)
  assert.equal(g.runner.hand.length, 1)
})

test('Each Méliès campus recovers a chosen Archives card on the predicted central only', () => {
  const centrals = ['hq', 'rd', 'archives']
  for (const [index, target] of centrals.entries()) for (const match of [true, false]) {
    const g = fixture('melies_u_only_the_brightest')
    const top = g.corp.deck[0], recovered = add(g, 'seamless_launch', 'discard')
    g.active = 'corp'
    play(g.emit('turnEnd'), () => index)
    assert.ok(!g.project('runner').corp.identity.face)
    g.active = 'runner'
    play(g.makeRun(match ? target : centrals[(index + 1) % 3]), d => {
      if (d.side === 'corp' && d.prompt?.startsWith('Trash ')) return label(d, /^Yes/)
      const i = d.options.findIndex(a => a.card === recovered.uid)
      return i < 0 ? next(d) : i
    })
    assert.equal(g.project('runner').corp.identity.face, index + 1)
    assert.equal(top.zone, match ? 'discard' : 'deck')
    assert.equal(recovered.zone, match ? 'hand' : 'discard')
    play(g.emit('turnEnd'))
    assert.ok(!g.corp.identity.marks.face)
  }
})

test('Freedom of Information reevaluates current tags before scoring', () => {
  const g = fixture()
  g.active = 'corp'
  const p = put(g, 'freedom_of_information', 'new')
  p.counters.advancement = 2
  play(g.tag(2))
  assert.ok(g.canScore(p))
  play(g.removeTags(1))
  assert.ok(!g.canScore(p))
  p.counters.advancement++
  play(g.score(p))
  assert.equal(g.corp.points, 2)
})

test('DZMZ discounts the first program only and T400 adds both memory and hand size', () => {
  const g = fixture()
  put(g, 'dzmz_optimizer')
  const diamond = put(g, 't400_memory_diamond')
  assert.equal(g.maxMemory(), 6)
  assert.equal(g.handSize('runner'), 6)
  play(g.install(add(g, 'unity')))
  assert.equal(g.runner.credits, 28)
  play(g.install(add(g, 'cleaver')))
  assert.equal(g.runner.credits, 25)
  const view = g.project('runner')
  const receipt = view.boardReceipts!.findLast(r => r.kind === 'price')!
  assert.equal(view.log.at(receipt.at - view.logCount! - 1), 'Runner installs Unity')
  assert.deepEqual([receipt.base, receipt.paid, receipt.parts], [3, 2, [{ label: cardName(cards.dzmz_optimizer), amount: -1 }]])
  play(g.trash(diamond))
  assert.equal(g.maxMemory(), 5)
  assert.equal(g.handSize('runner'), 5)
})

test('Carmen and Marjanah get their respective discounts after a successful run', () => {
  for (const success of [true, false]) {
    const g = fixture()
    if (success) play(g.makeRun('hq'))
    play(g.install(add(g, 'carmen')))
    assert.equal(g.runner.credits, success ? 27 : 25)
    const p = put(g, 'marjanah')
    run(g, rez(g, 'palisade')).phase = 'encounter-ice'
    pump(g, p, 1, 1)
    breakOne(g, p, success ? 1 : 2)
  }
})

test('Boi-Tatá discounts both abilities only when the Runner trashed their own installed card', () => {
  for (const who of ['runner', 'corp', 'game'] as const) {
    const g = fixture(), p = put(g, 'boi_tata')
    play(g.trashMany([put(g, 'cleaver')], who))
    run(g, rez(g, 'tithe')).phase = 'encounter-ice'
    pump(g, p, who === 'runner' ? 2 : 3, 3)
    breakOne(g, p, who === 'runner' ? 1 : 2)
  }
})

test('Unity and Echelon count installed icebreakers including themselves', () => {
  const g = fixture(), unity = put(g, 'unity'), echelon = put(g, 'echelon')
  put(g, 'conduit')
  assert.equal(g.strength(echelon), 2)
  run(g, rez(g, 'whitespace')).phase = 'encounter-ice'
  pump(g, unity, 1, 2)
  play(g.trash(echelon))
  pump(g, unity, 1, 1)
})

test('Gauss lasts one turn, Rising Tide counts heap fracters, Shibboleth checks either score area', () => {
  const g = fixture()
  const gauss = put(g, 'gauss'), tide = put(g, 'rising_tide'), decoder = put(g, 'shibboleth')
  assert.equal(g.strength(gauss), 4)
  g.serial++
  assert.equal(g.strength(gauss), 1)
  add(g, 'unity', 'discard')
  assert.equal(g.strength(tide), 1)
  play(g.trash(gauss))
  assert.equal(g.strength(tide), 2)
  g.move(gauss, 'hand')
  assert.equal(g.strength(tide), 1)
  for (const side of ['corp', 'runner'] as const) {
    g[side].points = 3
    assert.equal(g.strength(decoder), 3)
    g[side].points++
    assert.equal(g.strength(decoder), 1)
    g[side].points = 0
  }
})

test('Sang Kancil is cheaper during a run event than during a basic run', () => {
  for (const event of [true, false]) {
    const g = fixture(), p = put(g, 'sang_kancil')
    rez(g, 'whitespace')
    let before: number | undefined, checked = false
    play(event ? g.play(add(g, 'tread_lightly')) : g.makeRun('hq'), d => {
      if (d.options.some(o => o.server === 'hq')) return d.options.findIndex(o => o.server === 'hq')
      if (before !== undefined && !checked) {
        assert.equal(g.runner.credits, before - (event ? 1 : 3))
        assert.equal(g.strength(p), p.card.strength! + 2)
        checked = true
      } else if (!checked && d.phase === 'encounter-ice') {
        before = g.runner.credits
        return d.options.findIndex(o => o.card === p.uid && o.dynamic === 'pump')
      }
      return next(d)
    })
    assert.ok(checked)
  }
})

test('Alternate interfaces and counter breakers keep their ordinary boost and break prices', () => {
  for (const [id, ice, price, power, fee] of [
    ['begemot', 'palisade', 0, 0, 1],
    ['euler', 'whitespace', 1, 1, 2],
    ['living_mural', 'tithe', 1, 2, 1],
    ['nanuq', 'tithe', 1, 1, 2],
    ['odore', 'tithe', 3, 3, 2],
    ['orca', 'tithe', 2, 3, 2],
    ['penrose', 'whitespace', 0, 0, 1],
    ['revolver', 'tithe', 2, 3, undefined],
    ['utae', 'whitespace', 1, 1, undefined],
  ] as const) {
    const g = fixture(), target = rez(g, ice)
    add(g, 'sure_gamble')
    const p = put(g, id)
    if (id === 'begemot') assert.equal(g.strength(p), 3)
    run(g, target).phase = 'encounter-ice'
    if (power) pump(g, p, price, power)
    if (fee !== undefined) breakOne(g, p, fee)
  }
})

test('The Runner can break ice with its printed click or credit cost, except F2P while tagged', () => {
  for (const [id, clicks, credits, slots] of [
    ['ansel_2_0', 2, 0, 2], ['bran_1_0', 1, 0, 1], ['bumi_1_0', 1, 0, 1],
    ['hakarl_1_0', 1, 0, 1], ['n_pot', 0, 3, 1], ['f2p', 0, 2, 1],
  ] as const) {
    const g = fixture(), ice = rez(g, id), r = run(g, ice)
    r.phase = 'encounter-ice'
    if (id === 'f2p') {
      g.runner.tags = 1
      assert.ok(!menu(g, ice).length)
      g.runner.tags = 0
    }
    const a = menu(g, ice).find(o => o.breakSelected)
    assert.ok(a?.breakSelected, id)
    play(a.breakSelected(slots === 2 ? [0, 1] : [0]))
    assert.equal(g.runner.clicks, 4 - clicks)
    assert.equal(g.runner.credits, 30 - credits)
    assert.equal(r.subs.filter(s => s.broken).length, slots)
  }
})
