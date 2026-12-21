import assert from 'node:assert/strict'
import test from 'node:test'
import { publicChoice, semanticId } from '../../engine/choices.ts'
import { choiceValue, type Decision, type Option } from '../../engine/api.ts'
import { checkStoredBoard } from '../../engine/replayBoard.ts'
import { packBoard, visibleMove } from '../../engine/playback.ts'
import { english, labeled, msg, validMessageData } from '../../engine/messages.ts'
import { moveMessage, playedMove, readPlaybackMove, validPlaybackMove } from '../../engine/playbackMove.ts'
import { add, fixture, install, live } from '../rulings/corpRulingsHelpers.ts'

test('a hosted Corp install records both cards and a readable destination', () => {
  const g = fixture(true)
  const host = live(g, 'full_immersion_recstudio')
  const card = add(g, 'hostile_takeover')
  for (const side of ['corp', 'runner'] as const)
    g.apply(side, g.project(side).actions.find(a => a.kind === 'keep')!.key)
  const v = g.project('corp')
  const offer = v.actions.find(a => a.card === card.uid && a.server === 'host/' + host.uid)!
  g.apply('corp', offer.key)
  assert.equal(card.host, host)
  assert.notEqual(card.uid, offer.card)
  for (const seat of ['corp', 'omni', 'runner', 'spectator'] as const) {
    const view = g.project(seat)
    const owner = seat === 'corp' || seat === 'omni'
    const event = view.events!.findLast(e => e.kind === 'install')!
    assert.equal(event.uid, card.uid)
    assert.equal(event.host, host.uid)
    assert.equal(event.zone, 'hand')
    assert.equal(event.handUid, owner ? offer.card : undefined)
    assert.equal(event.id, owner ? card.id : undefined)
    if (!owner) {
      const wire = JSON.stringify(view)
      assert.ok(!wire.includes(offer.card!))
      assert.ok(!wire.includes(card.id))
    }
  }
  const recording = packBoard(g.project('runner'))
  checkStoredBoard({ ...recording, actions: [] })
  const hidden = recording.servers.flatMap(s => s.root).find(f => f.uid === host.uid)!.hosted![0]
  assert.equal(hidden.hostedSide, 'corp')
  assert.equal(hidden.id, undefined)
  assert.equal(hidden.seenId, undefined)

  const raw = JSON.parse(JSON.stringify(playedMove(v, offer.key, {})))
  assert.ok(validPlaybackMove(raw))
  const move = readPlaybackMove(raw)
  assert.equal(move.kind, 'install')
  assert.deepEqual(move.card, { id: card.id, uid: offer.card })
  assert.deepEqual(move.host, { id: host.id, uid: host.uid })
  assert.deepEqual(visibleMove(move, 'runner'), { kind: 'private', actor: 'corp' })
  assert.ok(!validPlaybackMove({ ...move, server: 'hq' }))
  assert.ok(validMessageData(moveMessage(move)))
  assert.equal(english(moveMessage(move)), 'Install Hostile Takeover · Host · Full Immersion RecStudio · 0₡')
})

test('the same break has the same facts across menu wording, ordering, wire generations and shortcuts', () => {
  const game = fixture()
  const breaker = install(game, 'cleaver')
  const ice = live(game, 'karuna', 'hq')
  const view = game.project('runner')
  const selected = { kind: 'ability', card: breaker.uid, id: breaker.id, key: '8.4', ...labeled(msg('Old button')),
    breakQuote: { ice: ice.uid, eligible: [0, 1], max: 2, boost: 1, price: 1, per: 2 } }
  view.prompt = 'Old question'
  view.actions = [selected]
  const plan = { breakPlan: { ice: ice.uid, subs: [0, 1] } }
  const move = playedMove(view, selected.key, plan)
  assert.equal(move.kind, 'break')
  assert.equal(move.credits, 2)
  assert.deepEqual(move.subroutines, [0, 1])
  assert.ok(validPlaybackMove(JSON.parse(JSON.stringify(move))))
  assert.equal(english(moveMessage(move)), 'Cleaver · Karunā · Break #1, #2 · 2₡')
  view.actions = [
    { key: '102.0', kind: 'ability', label: 'Unchosen button' },
    { ...selected, key: '102.1', ...labeled(msg('New button')) },
  ]
  view.prompt = 'New question'
  view.manualWindows = true
  view.pause = { reason: 'always', key: '102.1' }
  assert.deepEqual(playedMove(view, '102.1', plan), move)
  view.run = { phase: 'encounter-ice', server: 'hq', position: 1, ice: ice.uid }
  view.servers.find(s => s.id === 'hq')!.ice[0].subs = [
    { label: 'First', broken: false, fired: false },
    { label: 'Second', broken: false, fired: false },
    { label: 'Already resolved', broken: false, fired: true },
  ]
  view.actions = [{ kind: 'dynamic-ability', key: '2.1', label: 'Different shortcut',
    dynamic: 'auto-pump-and-break', card: breaker.uid, id: breaker.id, creditCost: 2 }]
  assert.deepEqual(playedMove(view, '2.1'), move)
  assert.doesNotMatch(JSON.stringify(move), /question|button|key|prompt|8\.4|manualWindows/)
})

test('selected cards retain their order, and a facedown target records a slot instead of its identity', () => {
  const game = fixture()
  const hidden = install(game, 'karuna', 'hq')
  const view = game.project('runner')
  view.actions = [
    { kind: 'select', key: '7.9', id: 'sure_gamble', label: 'Unrelated text', pickPurpose: 'trash' },
    { kind: 'select', key: '7.2', card: hidden.uid, label: 'Other text', pickPurpose: 'trash' },
  ]
  const selected = playedMove(view, '7.2', { pickKeys: ['7.2', '7.9'] })
  assert.equal(selected.kind, 'select')
  assert.deepEqual(selected.targets, [{ server: 'hq', zone: 'ice', position: 1 }, { id: 'sure_gamble' }])
  assert.equal(english(moveMessage(selected)), 'Trash HQ · ice 1, Sure Gamble')
  assert.ok(validPlaybackMove(selected))
  assert.equal(validPlaybackMove({ ...selected, targets: [{ id: 'sure_gamble', menu: [] }] }), false)
  assert.equal(validPlaybackMove({ ...selected, targets: [{ id: 'not_a_card' }] }), false)
  assert.equal(validPlaybackMove({ ...selected, targets: Array(513).fill({ hidden: true }) }), false)
  assert.equal(validPlaybackMove({ ...selected, route: [] }), false)
})

test('typed rule choices retain the selected subtypes and distinguish different ways to trash the same access', () => {
  const view = fixture().project('runner')
  view.actions = [
    { kind: 'choice', key: '1.0', label: 'A', message: { kind: 'iceType', type: 'sentry', present: true } },
    { kind: 'choice', key: '1.1', label: 'B', message: { kind: 'iceTypes', types: ['sentry', 'code gate'] } },
    { kind: 'choice', key: '1.2', label: 'C', access: 'trash', accessSource: 'gourmand' },
    { kind: 'choice', key: '1.3', label: 'D', access: 'trash', accessSource: 'eye_for_an_eye' },
  ]
  assert.deepEqual(playedMove(view, '1.0'), { kind: 'subtypes', actor: 'runner', types: ['sentry'], source: undefined })
  assert.equal(english(moveMessage(playedMove(view, '1.1'))), 'sentry + code gate')
  assert.notDeepEqual(playedMove(view, '1.2'), playedMove(view, '1.3'))
  assert.equal(validPlaybackMove({ ...playedMove(view, '1.0'), types: ['sentry', 'invalid'] }), false)
})

test('only public choice codes reach playback, never recovery identities or an off-turn response key', () => {
  const view = fixture().project('runner')
  const option: Option = { kind: 'choice', ...labeled(msg('Presentation only')) }
  const decision: Decision = { side: 'runner', phase: 'choice', options: [option] }
  view.actions = [{ kind: 'choice', key: '1.0', label: option.label }]
  const identity = (value: string) => semanticId(decision, { ...option, [choiceValue]: value })
  const selected = publicChoice(identity('stack'), 'runner')
  assert.equal(selected, 'stack')
  assert.equal(publicChoice(identity('stack'), 'corp'), undefined)
  assert.equal(publicChoice(identity('central/rd'), 'runner'), undefined)
  assert.equal(publicChoice(identity('["fund","hidden-card","trash",null,1]'), 'runner'), undefined)
  assert.equal(publicChoice(identity('karuna'), 'runner'), undefined)
  assert.equal(publicChoice('retired', 'runner'), undefined)
  const move = playedMove(view, '1.0', {}, 'runner', selected)
  assert.equal(move.kind, 'choice')
  assert.equal(move.mode, 'stack')
  assert.equal(english(moveMessage(move)), 'Stack')
  assert.deepEqual(playedMove(view, 'respond/hidden-ability', {}, 'corp'), { kind: 'respond', actor: 'corp' })
  for (const key of ['hold', 'funding', 'windows', 'stop/response/smart'])
    assert.deepEqual(playedMove(view, key), { kind: 'preference', actor: 'runner' })
})

test('a hidden or unrelated source cannot borrow a printed replay description', () => {
  const choice = { kind: 'choice', actor: 'runner', mode: 'remove' } as const
  assert.equal(english(moveMessage({ ...choice, source: { id: 'malandragem' } })), 'Malandragem · Remove Malandragem from game')
  assert.equal(english(moveMessage({ ...choice, source: { hidden: true } })), 'Facedown card · Decision')
  assert.equal(english(moveMessage({ ...choice, source: { id: 'cleaver' } })), 'Cleaver · Decision')
  assert.equal(english(moveMessage({ ...choice, mode: 'extract' })), 'Take the safe exit')
  assert.equal(english(moveMessage({ ...choice, mode: 'unmatched' })), 'No match · No access')
  for (const mode of ['extract', 'unmatched']) {
    assert.equal(english(moveMessage({ ...choice, mode, source: { hidden: true } })), 'Facedown card · Decision')
    assert.equal(english(moveMessage({ ...choice, mode, kind: 'ability' })), 'Ability')
  }
  const pump = { actor: 'runner', source: { id: 'pressure_spike' }, mode: 'threat-pump' } as const
  assert.equal(english(moveMessage({ ...pump, kind: 'ability', credits: 2 })), 'Pressure Spike · +9 strength · 2₡')
  assert.equal(english(moveMessage({ ...pump, kind: 'choice' })), 'Pressure Spike · Decision')
})

test('a replay names the identity face visible when the ability was chosen', () => {
  const view = fixture().project('corp')
  const id = 'earth_station_sea_headquarters'
  const identity = view.corp.identity
  Object.assign(identity, { id, face: 1 })
  view.actions = [{ key: 'one', kind: 'ability', card: identity.uid, id, label: 'Flip' }]
  const move = playedMove(view, 'one')
  identity.face = 0
  assert.ok(validPlaybackMove(move))
  assert.match(english(moveMessage(move)), /Earth Station: Ascending to Orbit/)
  assert.equal(validPlaybackMove({ ...move, source: { id, face: 2 } }), false)
  assert.equal(validPlaybackMove({ ...move, source: { hidden: true, face: 1 } }), false)
})
