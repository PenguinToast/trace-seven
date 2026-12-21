import test from 'node:test'
import assert from 'node:assert/strict'
import { abilityLabel, abilityMessage, board, cardChoices, corpShortcut, hostDrop, playDrop } from '../../ui/table/board.ts'
import { cardIntent } from '../../ui/table/cardIntent.ts'
import { basicOffers } from '../../ui/table/basicOffers.ts'
import { fixture, add, agenda, exercise, install, pick, start, step, live, scored } from '../rulings/corpRulingsHelpers.ts'
import { recommend } from '../../ai.ts'

test('placing a Corp card offers the exact host separately from replacing that host', () => {
  const g = fixture()
  const first = live(g, 'full_immersion_recstudio')
  const second = live(g, 'full_immersion_recstudio')
  const child = add(g, 'pad_campaign')
  start(g)
  const v = g.project('corp')
  const chosen = v.corp.hand.find(f => f.uid === child.uid)!
  const menu = board(v, v.actions, chosen)
  assert.deepEqual(menu.targets.get(first.server!)?.serverInstall?.required, [first.uid])
  assert.deepEqual(menu.targets.get(second.server!)?.serverInstall?.required, [second.uid])
  const host = menu.rootHosts.get(second.uid)!
  assert.notEqual(host, menu.rootHosts.get(first.uid))
  assert.ok(menu.primary.includes(host))
  assert.equal(board(v, v.actions).rootHosts.size, 0)
  g.apply('corp', host.key)
  assert.equal(child.host, second)
  assert.equal(first.zone, 'installed')
  assert.ok(!JSON.stringify(g.project('runner').servers).includes(child.id))
})

test('installed children own their turn actions but stay in an explicit target prompt', () => {
  const g = fixture()
  const studio = live(g, 'full_immersion_recstudio')
  const site = 'host/' + studio.uid
  const agenda = install(g, 'hostile_takeover', site)
  const asset = install(g, 'pad_campaign', site)
  const launch = add(g, 'seamless_launch')
  start(g)
  const v = g.project('corp')
  const menu = board(v, v.actions)
  for (const child of [agenda, asset]) {
    const action = v.actions.find(a => a.card === child.uid)!
    const face = menu.cards.get(action)!
    assert.equal(face.uid, child.uid)
    assert.ok(!menu.primary.includes(action))
    assert.ok(board(v, v.actions, face).primary.includes(action))
  }
  g.apply('corp', v.actions.find(a => a.card === launch.uid)!.key)
  const prompt = g.project('corp')
  const choices = board(prompt, prompt.actions).primary
  assert.ok(choices.some(a => a.card === asset.uid))
  g.apply('corp', choices.find(a => a.card === agenda.uid)!.key)
  assert.equal(agenda.counters.advancement, 2)
})

test('identical programs on a host keep separate actions and virus counters', () => {
  const g = fixture()
  g.active = 'runner'
  const host = install(g, 'djinn')
  const copies = [1, 3].map(n => {
    const p = add(g, 'gorman_drip_v1')
    exercise(g.install(p), d => pick(d, host))
    p.counters.virus = n
    return p
  })
  start(g)
  const v = g.project('runner')
  const menu = board(v, v.actions)
  for (const child of copies) {
    const [action] = menu.plays.get(child.uid)!
    assert.equal(menu.cards.get(action)?.counters?.virus, child.counters.virus)
    assert.ok(!menu.primary.includes(action))
  }
  g.apply('runner', menu.plays.get(copies[1].uid)![0].key)
  assert.equal(copies[0].host, host)
  assert.equal(g.runner.credits, v.runner.credits + 3)
})

test('A tag stays visible until removed, even when the Runner cannot afford to clear it', () => {
  const g = fixture()
  g.active = 'runner'
  g.runner.tags = g.runner.credits = 1
  g.runner.deck.length = 0
  start(g)
  const offers = () => {
    const v = g.project('runner')
    return basicOffers(v, board(v, v.actions).primary)
  }
  const poor = offers()
  assert.equal(poor.showThird, true)
  assert.equal(poor.count, 1)
  assert.equal(poor.third, undefined)
  assert.equal(poor.draw, undefined)
  g.apply('runner', poor.credit!.key)
  const remove = offers().third!
  assert.equal(remove.kind, 'remove-tag')
  assert.equal(remove.creditCost, 2)
  g.apply('runner', remove.key)
  assert.equal(g.runner.credits, 0)
  assert.equal(offers().showThird, false)
})

test('Purge counts installed viruses on ice and its trojan but excludes cards held out of play', () => {
  const g = fixture()
  const ice = install(g, 'palisade', 'hq')
  ice.counters.virus = 2
  const bot = install(g, 'botulus')
  bot.counters.virus = 3
  const madani = install(g, 'madani')
  const held = add(g, 'leech')
  g.host(madani, held)
  held.counters.virus = 4
  start(g)
  const v = g.project('corp')
  const { count, third } = basicOffers(v, board(v, v.actions).primary)
  assert.equal(count, 5)
  assert.equal(third?.kind, 'purge')
  g.apply('corp', third.key)
  assert.equal(ice.counters.virus + bot.counters.virus, 0)
  assert.equal(held.counters.virus, 4)
})

test('Only a purge with no effect moves to Match, and a lesson can still teach it directly', () => {
  for (const trigger of [false, true]) {
    const g = fixture()
    if (trigger) scored(g, 'cyberdex_sandbox')
    start(g)
    const v = g.project('corp')
    const purge = v.actions.find(a => a.kind === 'purge')!
    const menu = board(v, v.actions)
    const offers = basicOffers(v, menu.primary)
    assert.equal(offers.count, 0)
    assert.equal(offers.showThird, trigger)
    assert.equal(offers.third, trigger ? purge : undefined)
    assert.equal(menu.emptyPurge, trigger ? undefined : purge)
    assert.ok(!menu.extra.includes(purge))
    assert.ok(board(v, [purge], undefined, true).primary.includes(purge))
    g.apply('corp', (offers.third ?? menu.emptyPurge)!.key)
    assert.equal(g.corp.clicks, 0)
    assert.equal(g.corp.credits, v.corp.credits + (trigger ? 4 : 0))
  }
})

test('A zero-damage operation needs an explicit choice from the card panel', () => {
  const g = fixture(), op = add(g, 'neurospike')
  start(g)
  const v = g.project('corp')
  const card = v.corp.hand.find(f => f.uid === op.uid)!
  const [action] = board(v, v.actions, card).primary
  assert.ok(action.secondary)
  assert.equal(action.playWarning, '0 damage')
  assert.match(action.label, /0 damage/)
  assert.equal(board(v, v.actions).plays.has(card.uid), false)
  assert.equal(playDrop(v, v.actions, card.uid), undefined)
  assert.notEqual(recommend(v)?.action.key, action.key)
  g.apply('corp', action.key)
  assert.equal(op.zone, 'discard')
  assert.equal(g.corp.clicks, 2)
})

test('Repeated clicks advance Urtica facedown, and a final tap cannot reveal it', () => {
  const g = fixture()
  const trap = install(g, 'urtica_cipher', 'new')
  const asset = install(g, 'spin_doctor', 'new')
  start(g)
  const credits = g.corp.credits
  for (let n = 1; n <= 3; n++) {
    const v = g.project('corp')
    const menu = board(v, v.actions)
    const plays = menu.plays.get(trap.uid)!
    const advance = corpShortcut(plays)!
    assert.equal(advance.kind, 'advance')
    const face = menu.cards.get(advance)!
    assert.deepEqual(board(v, v.actions, face).primary.map(a => a.kind).sort(), ['advance', 'rez'])
    g.apply('corp', advance.key)
    assert.equal(g.corp.credits, credits - n)
    assert.equal(g.corp.clicks, 3 - n)
    const hidden = g.project('runner').servers.flatMap(s => s.root).find(f => f.counters?.advancement === n)
    assert.ok(hidden)
    assert.equal(hidden.id, undefined)
  }
  const v = g.project('corp')
  const menu = board(v, v.actions)
  const remaining = menu.plays.get(trap.uid)!
  assert.deepEqual(remaining.map(a => a.kind), ['rez'])
  assert.equal(corpShortcut(remaining), undefined)
  assert.equal(corpShortcut(menu.plays.get(asset.uid)!)?.kind, 'rez')
  g.apply('corp', remaining[0].key)
  assert.equal(trap.rezzed, true)
})

test('Conduit uses its own run, while trash costs and competing abilities stay explicit', () => {
  const g = fixture()
  const conduit = install(g, 'conduit')
  const fermenter = install(g, 'fermenter')
  const artist = install(g, 'the_artist')
  add(g, 'unity')
  start(g)
  for (let i = 0; i < 3; i++) step(g, 'credit')
  step(g, 'end-turn')
  step(g, 'select')
  const v = g.project('runner')
  const activations = (p: typeof conduit) => v.actions.filter((a) => a.card === p.uid)
  const run = activations(conduit)[0]
  assert.equal(abilityLabel({ ...run, label: 'Use the installed program' }), 'Run R&D')
  assert.deepEqual(abilityMessage(run), { key: 'Run R&D' })
  assert.ok(v.actions.some((a) => a.kind === 'run' && a.server === 'rd' && a !== run))
  const selected = v.rig.find(f => f.uid === conduit.uid)!
  assert.deepEqual([...board(v, v.actions, selected).targets], [['rd', run]])
  assert.equal(playDrop(v, v.actions, conduit.uid), undefined)
  const quick = (p: typeof conduit) =>
    cardIntent(v, v.rig.find(f => f.uid === p.uid)!, activations(p), { quick: true })?.action
  assert.equal(quick(conduit), run)
  assert.equal(quick(fermenter), activations(fermenter)[0])
  assert.deepEqual(quick(fermenter)?.terms?.boardPrice, { clicks: 1, trash: true })
  assert.equal(activations(artist).length, 2)
  assert.equal(quick(artist), undefined)
  const competing = { ...run, key: 'alternate', secondary: true }
  const guided = { ...v, actions: [...v.actions, competing] }
  assert.equal(cardIntent(guided, selected, [run], { quick: true, taught: run })?.action, undefined)
  g.apply('runner', run.key)
  assert.equal(g.run?.server, 'rd')
  assert.equal(g.run?.source, conduit)
})

test('Let Them Dream routes the chosen central by ID, even if a different option is labelled HQ', () => {
  const g = fixture()
  const score = agenda(g, 'let_them_dream')
  const archived = add(g, 'offworld_office', 'discard')
  const other = add(g, 'hostile_takeover', 'discard')
  start(g)
  step(g, 'score', score)
  const v = g.project('corp')
  const decline = v.actions.find(a => a.mode === 'decline')!
  decline.label = 'HQ'
  const search = v.actions.find(a => a.mode === 'archives')!
  search.label = 'Search your discard pile'
  const menu = board(v, v.actions)
  assert.equal(menu.targets.get('hq')?.mode, 'hq')
  assert.equal(menu.targets.get('archives'), search)
  assert.deepEqual(menu.primary, [decline])
  g.apply('corp', menu.targets.get('archives')!.key)
  // Once committed to Archives, the Corp must reveal an eligible agenda.
  // Two candidates keep the private choice open even in Smart timing.
  const choices = g.project('corp').actions
  assert.deepEqual(new Set(choices.map(a => a.card)), new Set([archived.uid, other.uid]))
  assert.ok(!g.project('runner').log.some(line => line.includes('Offworld Office')))
  g.apply('corp', choices.find(a => a.card === archived.uid)!.key)
  assert.ok(g.project('runner').log.some(line => line.includes('reveals Offworld Office')))
  g.apply('corp', g.project('corp').actions.find(a => a.mode === 'hq')!.key)
  assert.ok(g.corp.hand.includes(archived))
  assert.ok(g.corp.discard.includes(other))
})

test('A grip drop uses that copy and its legal destinations, without bypassing lesson choices', () => {
  const g = fixture()
  add(g, 'jailbreak')
  const source = add(g, 'jailbreak')
  const botulus = add(g, 'botulus')
  const ice = [install(g, 'palisade', 'rd'), install(g, 'palisade', 'rd')]
  start(g)
  for (let i = 0; i < 3; i++) step(g, 'credit')
  step(g, 'end-turn')
  step(g, 'select')
  const v = g.project('runner')
  const hosted = playDrop(v, v.actions, botulus.uid)!
  assert.deepEqual(hostDrop(hosted)?.iceHosts, ice.map(i => i.uid))
  assert.equal(hostDrop(hosted, hosted), undefined)
  const card = v.runner.hand.find(f => f.uid === source.uid)!
  const play = playDrop(v, v.actions, card.uid)!
  const destinations = board(v, v.actions, card).targets
  assert.deepEqual([...destinations.keys()].sort(), ['hq', 'rd'])
  assert.equal(destinations.get('hq'), play)
  assert.equal(board(v, [play], card, true).targets.size, 0)
  assert.equal(playDrop(v, [], card.uid), undefined)
  const ambiguous = { ...v, actions: [...v.actions, { ...play, key: 'another mode' }] }
  assert.equal(playDrop(ambiguous, [play], card.uid), undefined)
  assert.equal(board(ambiguous, [play], card).targets.size, 0)
  g.apply('runner', play.key)
  const choice = g.project('runner')
  g.apply('runner', board(choice, choice.actions).targets.get('hq')!.key)
  assert.equal(g.run?.server, 'hq')
  assert.equal(g.run?.source, source)
})

test('Petty Cash in HQ cannot hide the independent play from Archives', () => {
  const g = fixture()
  const hand = add(g, 'petty_cash')
  const archived = add(g, 'petty_cash', 'discard')
  start(g)
  const v = g.project('corp')
  const menu = board(v, v.actions)
  const play = v.actions.find((a) => a.card === hand.uid)!
  assert.equal(menu.cards.get(play)?.uid, hand.uid)
  const replay = v.actions.find((a) => a.card === archived.uid)
  assert.ok(replay)
  assert.deepEqual(menu.plays.get(hand.uid), [play])
  assert.deepEqual(menu.plays.get(archived.uid), [replay])
  assert.ok(board(v, v.actions, menu.cards.get(play)).piles.corp.has(menu.cards.get(replay)!))
  assert.deepEqual([...menu.piles.corp], [menu.cards.get(replay)])
  assert.ok(!menu.primary.includes(replay))
  assert.equal(cardChoices(v, v.actions), undefined)
  assert.deepEqual(board(v, v.actions, menu.cards.get(replay)).primary, [replay])
  const before = g.corp.credits
  g.apply('corp', replay.key)
  assert.equal(g.corp.credits, before + 2)
  assert.equal(hand.zone, 'hand')
  assert.equal(archived.zone, 'other')
})

test('Heap choices use the exact visible copy and never identify concealed Archives cards', () => {
  const g = fixture()
  add(g, 'cleaver', 'discard')
  add(g, 'cleaver', 'discard')
  add(g, 'offworld_office', 'discard')
  const v = g.project('runner')
  const [heap] = v.runner.discard
  const hidden = v.corp.discard[0]
  const pick = { kind: 'select', key: '0', card: heap.uid, label: 'Cleaver' }
  const concealed = { kind: 'select', key: '1', card: hidden.uid, label: 'Facedown card' }
  const order = { kind: 'choice', key: '2', card: heap.uid, label: 'Cleaver' }
  const actions = [pick, concealed, order]
  const menu = board({ ...v, actions, phase: 'choice' }, actions)
  assert.deepEqual([...menu.piles.runner], [heap])
  assert.equal(menu.piles.corp.size, 0)
  assert.deepEqual(menu.primary, [concealed, order])
  const picker = cardChoices({ ...v, phase: 'choice' }, actions)!
  assert.equal(picker.automatic, true)
  assert.deepEqual(picker.items.map(({ face }) => face.uid), [heap.uid, hidden.uid])
  assert.equal(picker.items[1].face.id, undefined)
  assert.deepEqual(picker.alternatives, [order])
})

test('A hand offer keeps its alternative, a required payment opens the picker and a mixed choice keeps both copies', () => {
  const g = fixture()
  const grip = add(g, 'cleaver')
  const heap = add(g, 'cleaver', 'discard')
  const v = { ...g.project('runner'), phase: 'choice' }
  const options = [grip, heap].map(p => ({ key: p.uid, kind: 'select', card: p.uid, id: p.id, label: p.card.title }))
  const decline = { key: 'skip', kind: 'choice', label: 'Decline' }
  const optional = cardChoices(v, [options[0], decline])!
  assert(optional.offer === 'card' && !optional.automatic)
  assert.deepEqual(optional.alternatives, [decline])
  const payment = cardChoices(v, [{ ...options[0], pickPurpose: 'trash' }])!
  assert(payment.automatic && !payment.offBoard && payment.offer === 'picker')
  assert.deepEqual(payment.alternatives, [])
  const picks = cardChoices(v, [...options, decline])!
  assert(picks.automatic && picks.offBoard && !picks.offer)
  assert.deepEqual(picks.items.map(({zone, a}) => [zone, a.key]), [['Grip', grip.uid], ['Heap', heap.uid]])
  assert.deepEqual(picks.alternatives, [decline])
})

test('An installed target gets a direct offer only when its identity is visible to the choosing seat', () => {
  const g = fixture()
  const ice = install(g, 'palisade', 'hq')
  const choices = () => cardChoices({ ...g.project('runner'), phase: 'choice' }, [
    { kind: 'select', label: 'Mark', card: ice.uid, key: '0', pickPurpose: 'markIce' },
  ])!
  assert.equal(choices().items[0].face.id, undefined)
  assert(!choices().offer)
  ice.faceup = true
  assert(choices().offer)
})

test('Choosing an agenda keeps both the install destination and the expend ability', () => {
  const g = fixture()
  const agenda = add(g, 'slash_and_burn_agriculture')
  install(g, 'urtica_cipher', 'new')
  start(g)
  const v = g.project('corp')
  const chosen = v.corp.hand.find((f) => f.uid === agenda.uid)!
  const menu = board(v, v.actions, chosen)
  const plays = board(v, v.actions).plays.get(chosen.uid)!
  const intent = cardIntent(v, chosen, plays, { quick: true, inHand: true })!
  assert.equal(intent.action, undefined)
  assert.equal(intent.badge, 'Install / Expend')
  assert.equal(menu.targets.size, 2)
  const destination = menu.targets.get('new')!
  assert.equal(destination.card, chosen.uid)
  const expend = menu.primary.find(a => a.card === chosen.uid && a.kind === 'expend')!

  // A lesson restricted to one option must still check the full menu for competing costs.
  const alternate = { ...destination, key: 'alternate', label: 'Install with a different cost' }
  const guided = board({ ...v, actions: [...v.actions, alternate] }, [alternate], chosen)
  assert.equal(guided.targets.has('new'), false)
  assert.deepEqual(guided.primary, [alternate])
  g.apply('corp', expend.key)
  assert.equal(agenda.zone, 'discard')
})

test('Both Nico Campaigns remain explicit choices when a final payout would exhaust R&D', () => {
  const g = fixture()
  live(g, 'nico_campaign').counters.credit = 3
  live(g, 'nico_campaign')
  step(g, 'keep')
  g.corp.deck.length = 0
  step(g, 'keep')
  const v = g.project('corp')
  assert.equal(v.phase, 'choice')
  assert.equal(v.actions.length, 2)
  assert.deepEqual(board(v, v.actions).primary, v.actions)
})
