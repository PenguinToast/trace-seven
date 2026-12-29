import { examples } from './examples.ts'
import test from 'node:test'
import assert from 'node:assert/strict'
import { abilityLabel, abilityMessage, board, cardChoices, corpShortcut, hostDrop, playDrop } from '../../ui/table/board.ts'
import { sourceChoices } from '../../ui/table/duplicateGroups.ts'
import { cardIntent } from '../../ui/table/cardIntent.ts'
import { basicOffers } from '../../ui/table/basicOffers.ts'
import { installCostAfter } from '../../engine/installLocation.ts'
import { moveMessage, readPlaybackMove } from '../../engine/playbackMove.ts'
import { english } from '../../engine/messages.ts'
import { packBoard, playbackWriter, restorePlayback } from '../../engine/playback.ts'
import { recommend } from '../../ai.ts'

const samples = examples('board')

test('a replacement previews the quoted layer price, including mandatory fees and deferred discounts', () => {
  const ice = { server: 'hq', zone: 'ice' as const, minimum: 0 }
  for (const [offer, expected] of [
    [{ cost: 1, costsByRemoval: [1, 1, 1] }, [1, 1, 1]],
    [{ cost: 3, costsByRemoval: [3, 2, 0] }, [3, 2, 0]],
    [{ cost: 3, emptyCost: 0 }, [3, 2, 0]], // Older server
    [{}, [undefined, undefined, undefined]], // Split discount
  ] as const) {
    for (const [n, amount] of expected.entries())
      assert.equal(installCostAfter({ ...ice, ...offer }, n, 2), amount)
  }
})

test('replay numbers replacements on the old row without guessing an absent or hidden copy', () => {
  const view = samples.view('placing-corp-card-offers-the/corp')
  const site = view.servers.find(s => s.id === 'hq')!
  const inside = { uid: 'in', id: 'ice_wall' }, outside = { uid: 'out', id: 'ice_wall' }
  site.ice = [inside, outside]
  site.root = [{ uid: 'first', id: 'crisium_grid' }, { uid: 'second', id: 'crisium_grid' }]
  const install = { kind: 'install', actor: 'corp', server: 'hq', card: { id: 'archer' } }
  const fact = readPlaybackMove({ ...install, removed: [outside, inside], credits: 0 })
  const caption = english(moveMessage(fact, view))
  assert.equal(caption, 'Install Archer · HQ · Trash #1 Ice Wall, #2 Ice Wall · 0₡')
  assert.equal(english(moveMessage(readPlaybackMove({ ...install, card: { id: 'ash_2x3zb9cy' },
    removed: [site.root[1]] }), view)).endsWith('Trash #2 Crisium Grid'), true)
  for (const ref of [{ id: 'ice_wall' }, { ...inside, uid: 'gone' }, { ...outside, id: 'palisade' }, { hidden: true }])
    assert.doesNotMatch(english(moveMessage(readPlaybackMove({ ...install, removed: [ref] }), view)), /#/)
  const writer = playbackWriter({ version: 'prior', perspective: 'corp', branch: 0 })
  writer.append({ kind: 'opening' }, () => packBoard(view))
  site.ice = [{ uid: 'new', id: 'archer' }]
  writer.append(fact, () => packBoard(view))
  const replay = restorePlayback(writer.tape)
  assert.equal(replay.decisions[1], 'corp · ' + caption)
  assert.deepEqual(replay.moves![1], { ...install, removed: [outside, inside], credits: 0 })
})

test('placing a Corp card offers the exact host separately from replacing that host', () => {
  const first = { uid: '86UT8AlWwvFZes', id: 'full_immersion_recstudio', server: 'remote1' }
  const second = { uid: '-zgnpsCwyWYB3F', id: 'full_immersion_recstudio', server: 'remote2' }
  const child = { uid: 'cMp7hLXXCBt8vO', id: 'pad_campaign' }
  const v = samples.view('placing-corp-card-offers-the/corp')
  const chosen = v.corp.hand.find(f => f.uid === child.uid)!
  const menu = board(v, v.actions, chosen)
  assert.deepEqual(menu.targets.get(first.server!)?.serverInstall?.required, [first.uid])
  assert.deepEqual(menu.targets.get(second.server!)?.serverInstall?.required, [second.uid])
  const host = menu.rootHosts.get(second.uid)!
  assert.notEqual(host, menu.rootHosts.get(first.uid))
  assert.ok(menu.primary.includes(host))
  assert.equal(board(v, v.actions).rootHosts.size, 0)
  assert.ok(!JSON.stringify(samples.view('placing-corp-card-offers-the/runner').servers).includes(child.id))
})

test('installed children own their turn actions but stay in an explicit target prompt', () => {
  const agenda = { uid: '-zgnpsCwyWYB3F', id: 'hostile_takeover' }
  const asset = { uid: 'sYwrQ8o_8T8CXl', id: 'pad_campaign' }
  const v = samples.view('installed-children-own-their-turn/corp')
  const menu = board(v, v.actions)
  for (const child of [agenda, asset]) {
    const action = v.actions.find(a => a.card === child.uid)!
    const face = menu.cards.get(action)!
    assert.equal(face.uid, child.uid)
    assert.ok(!menu.primary.includes(action))
    assert.ok(board(v, v.actions, face).primary.includes(action))
  }
  const prompt = samples.view('installed-children-own-their-turn/prompt')
  const choices = board(prompt, prompt.actions).primary
  assert.ok(choices.some(a => a.card === asset.uid))
})

test('identical programs on a host keep separate actions and virus counters', () => {
  const v = samples.view('identical-programs-host-keep-separate/runner')
  const menu = board(v, v.actions)
  const copies = v.rig[0].hosted!
  assert.equal(copies.length, 2)
  for (const child of copies) {
    const [action] = menu.plays.get(child.uid)!
    assert.equal(menu.cards.get(action)?.counters?.virus, child.counters?.virus)
    assert.ok(!menu.primary.includes(action))
  }
})

test('A tag stays visible until removed, even when the Runner cannot afford to clear it', () => {
  const offers = (index: number) => {
    const v = samples.view('tag-stays-visible-until-removed/runner', index)
    return basicOffers(v, board(v, v.actions).primary)
  }
  const poor = offers(0)
  assert.equal(poor.showThird, true)
  assert.equal(poor.count, 1)
  assert.equal(poor.third, undefined)
  assert.equal(poor.draw, undefined)
  const remove = offers(1).third!
  assert.equal(remove.kind, 'remove-tag')
  assert.equal(remove.creditCost, 2)
  assert.equal(offers(2).showThird, false)
})

test('Purge counts installed viruses on ice and its trojan but excludes cards held out of play', () => {
  const v = samples.view('purge-counts-installed-viruses-ice/corp')
  const { count, third } = basicOffers(v, board(v, v.actions).primary)
  assert.equal(count, 5)
  assert.equal(third?.kind, 'purge')
  const runner = { ...v.runner, identity: { ...v.runner.identity, counters: { virus: 2 } } }
  const corp = { ...v.corp, identity: { ...v.corp.identity, counters: { virus: 1 } } }
  assert.equal(basicOffers({ ...v, runner, corp }, v.actions).count, 8)
})

test('Only a purge with no effect moves to Match, and a lesson can still teach it directly', () => {
  for (const trigger of [false, true]) {
    const v = samples.view('only-purge-with-effect-moves/corp', Number(trigger))
    const purge = v.actions.find(a => a.kind === 'purge')!
    const menu = board(v, v.actions)
    const offers = basicOffers(v, menu.primary)
    assert.equal(offers.count, 0)
    assert.equal(offers.showThird, trigger)
    assert.equal(offers.third, trigger ? purge : undefined)
    assert.equal(menu.emptyPurge, trigger ? undefined : purge)
    assert.ok(!menu.extra.includes(purge))
    assert.ok(board(v, [purge], undefined, true).primary.includes(purge))
  }
})

test('A zero-damage operation needs an explicit choice from the card panel', () => {
  const op = { uid: 'sUaCutnJ_P4ii2', id: 'neurospike' }
  const v = samples.view('zero-damage-operation-needs-explicit/corp')
  const card = v.corp.hand.find(f => f.uid === op.uid)!
  const [action] = board(v, v.actions, card).primary
  assert.ok(action.secondary)
  assert.equal(action.playWarning, '0 damage')
  assert.match(action.label, /0 damage/)
  assert.equal(board(v, v.actions).plays.has(card.uid), false)
  assert.equal(playDrop(v, v.actions, card.uid), undefined)
  assert.notEqual(recommend(v)?.action.key, action.key)
})

test('Repeated clicks advance Urtica facedown, and a final tap cannot reveal it', () => {
  const trap = { uid: '86UT8AlWwvFZes', id: 'urtica_cipher', server: 'remote1' }
  const asset = { uid: '-zgnpsCwyWYB3F', id: 'spin_doctor', server: 'remote2' }
  for (let n = 1; n <= 3; n++) {
    const v = samples.view('repeated-clicks-advance-urtica-facedown/corp', n - 1)
    const menu = board(v, v.actions)
    const plays = menu.plays.get(trap.uid)!
    const advance = corpShortcut(plays)!
    assert.equal(advance.kind, 'advance')
    const face = menu.cards.get(advance)!
    assert.deepEqual(board(v, v.actions, face).primary.map(a => a.kind).sort(), ['advance', 'rez'])
    const hidden = samples.view('repeated-clicks-advance-urtica-facedown/hidden', n - 1).servers.flatMap(s => s.root).find(f => f.counters?.advancement === n)
    assert.ok(hidden)
    assert.equal(hidden.id, undefined)
  }
  const v = samples.view('repeated-clicks-advance-urtica-facedown/corp2')
  const menu = board(v, v.actions)
  const remaining = menu.plays.get(trap.uid)!
  assert.deepEqual(remaining.map(a => a.kind), ['rez'])
  assert.equal(corpShortcut(remaining), undefined)
  assert.equal(corpShortcut(menu.plays.get(asset.uid)!)?.kind, 'rez')
})

test('Conduit uses its own run, while trash costs and competing abilities stay explicit', () => {
  const conduit = { uid: 'sUaCutnJ_P4ii2', id: 'conduit' }
  const fermenter = { uid: '86UT8AlWwvFZes', id: 'fermenter' }
  const artist = { uid: '4Fm3phWnDRyggb', id: 'the_artist' }
  const v = samples.view('conduit-uses-its-own-run/runner')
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
})

test('Let Them Dream routes the chosen central by ID, even if a different option is labelled HQ', () => {
  const archived = { uid: '4Fm3phWnDRyggb', id: 'offworld_office' }
  const other = { uid: '-zgnpsCwyWYB3F', id: 'hostile_takeover' }
  const v = samples.view('let-them-dream-routes-the/corp')
  const decline = v.actions.find(a => a.mode === 'decline')!
  decline.label = 'HQ'
  const search = v.actions.find(a => a.mode === 'archives')!
  search.label = 'Search your discard pile'
  const menu = board(v, v.actions)
  assert.equal(menu.targets.get('hq')?.mode, 'hq')
  assert.equal(menu.targets.get('archives'), search)
  assert.deepEqual(menu.primary, [decline])
  // Once committed to Archives, the Corp must reveal an eligible agenda.
  // Two candidates keep the private choice open even in Smart timing.
  const choices = samples.view('let-them-dream-routes-the/choices').actions
  assert.deepEqual(new Set(choices.map(a => a.card)), new Set([archived.uid, other.uid]))
  assert.ok(!samples.view('let-them-dream-routes-the/runner').log.some(line => line.includes('Offworld Office')))
  assert.ok(samples.view('let-them-dream-routes-the/runner2').log.some(line => line.includes('reveals Offworld Office')))
})

test('A grip drop uses that copy and its legal destinations, without bypassing lesson choices', () => {
  const source = { uid: '86UT8AlWwvFZes', id: 'jailbreak' }
  const botulus = { uid: '4Fm3phWnDRyggb', id: 'botulus' }
  const ice = [{ uid: 'cMp7hLXXCBt8vO', id: 'palisade', server: 'rd' }, { uid: '9OhLtaUp7VLyp-', id: 'palisade', server: 'rd' }]
  const v = samples.view('grip-drop-uses-that-copy/runner')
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
  const choice = samples.view('grip-drop-uses-that-copy/choice')
  assert.ok(board(choice, choice.actions).targets.get('hq')?.key)
})

test('Petty Cash in HQ cannot hide the independent play from Archives', () => {
  const hand = { uid: 'sUaCutnJ_P4ii2', id: 'petty_cash' }
  const archived = { uid: '86UT8AlWwvFZes', id: 'petty_cash' }
  const v = samples.view('petty-cash-cannot-hide-the/corp')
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
})

test('Heap choices use the exact visible copy and never identify concealed Archives cards', () => {
  const v = samples.view('heap-choices-use-the-exact/runner')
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
  const grip = { uid: 'sUaCutnJ_P4ii2', id: 'cleaver' }
  const heap = { uid: '86UT8AlWwvFZes', id: 'cleaver' }
  const v = { ...samples.view('hand-offer-keeps-its-alternative/runner'), phase: 'choice' }
  const options = [grip, heap].map(p => ({ key: p.uid, kind: 'select', card: p.uid, id: p.id, label: 'Cleaver' }))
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

test('A protection picker groups only interchangeable rig sources and retains all signed copies', () => {
  const a = { uid: 'a', id: 'fall_guy' }
  const b = { uid: 'b', id: 'fall_guy' }
  const v = { ...samples.view('hand-offer-keeps-its-alternative/runner'), phase: 'choice', rig: [a, b] }
  const actions = [a, b].map(p => ({ kind: 'select', card: p.uid, id: p.id, key: 'pick.' + p.uid, label: 'Fall Guy' }))
  const decline = { key: 'skip', kind: 'choice', label: 'Decline' }
  const raw = [...actions, decline]
  const interchangeable = [['b', 'a']]
  const grouped = cardChoices({ ...v, interchangeable }, raw)!
  const panel = sourceChoices(raw, interchangeable)
  assert.deepEqual(panel.shown, [actions[0], decline])
  assert.equal(panel.counts?.get(actions[0]), 2)
  const other = { ...decline, card: 'a' }
  assert.deepEqual(sourceChoices([...actions, other], interchangeable).shown, [actions[0], other])
  assert.equal(grouped.items.length, 1)
  assert.deepEqual(grouped.items[0].copies, actions)
  assert.deepEqual(grouped.alternatives, [decline])
  assert.deepEqual(cardChoices(v, raw)!.items.map(i => i.a), actions)
  const host = { uid: 'host', id: 'off_campus_apartment', hosted: [a] }
  const hosted = cardChoices({ ...v, rig: [host, b] }, raw)!
  assert.deepEqual(hosted.items.map(i => i.a), actions)
  assert.notEqual(hosted.items[0].zone, hosted.items[1].zone)
  assert.deepEqual(hosted.alternatives, [decline])
})

test('An installed target gets a direct offer only when its identity is visible to the choosing seat', () => {
  const ice = { uid: '86UT8AlWwvFZes', id: 'palisade', server: 'hq' }
  const choices = (index: number) => cardChoices({ ...samples.view('installed-target-gets-direct-offer/choices', index), phase: 'choice' }, [
    { kind: 'select', label: 'Mark', card: ice.uid, key: '0', pickPurpose: 'markIce' },
  ])!
  assert.equal(choices(0).items[0].face.id, undefined)
  assert(!choices(1).offer)
  assert(choices(2).offer)
})

test('Choosing an agenda keeps both the install destination and the expend ability', () => {
  const agenda = { uid: 'sUaCutnJ_P4ii2', id: 'slash_and_burn_agriculture' }
  const v = samples.view('choosing-agenda-keeps-both-the/corp')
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
  assert.ok(expend)
  // A lesson restricted to one option must still check the full menu for competing costs.
  const alternate = { ...destination, key: 'alternate', label: 'Install with a different cost' }
  const guided = board({ ...v, actions: [...v.actions, alternate] }, [alternate], chosen)
  assert.equal(guided.targets.has('new'), false)
  assert.deepEqual(guided.primary, [alternate])
})

test('Both Nico Campaigns remain explicit choices when a final payout would exhaust R&D', () => {
  const v = samples.view('both-nico-campaigns-remain-explicit/corp')
  assert.equal(v.phase, 'choice')
  assert.equal(v.actions.length, 2)
  assert.deepEqual(board(v, v.actions).primary, v.actions)
})
