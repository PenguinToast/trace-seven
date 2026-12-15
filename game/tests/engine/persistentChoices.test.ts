import test from 'node:test'
import assert from 'node:assert/strict'
import { derez } from '../../engine/cards/shared/extras.ts'
import { blockedBreaks } from '../../engine/breakers.ts'
import { cardMention, cardName, english } from '../../engine/messages.ts'
import { def } from '../../engine/pieces.ts'
import { add, fixture, next, play, put, rez, run } from '../rulings/rigCases.ts'
import { fixture as table, identity, pick } from '../rulings/corpRulingsHelpers.ts'

test('Separate sources can choose the same hosted ice. Hiding a source removes only its link', () => {
  const g = table(true)
  g.active = 'runner'
  g.corp.credits = 30
  const ice = put(g, 'ansel_1_0', 'hq')
  const boom = put(g, 'boomerang')
  const hidden = g.project('spectator')
  assert.equal(hidden.choices?.[0].card, ice.uid)
  assert.ok(!JSON.stringify(hidden.choices).includes(ice.id))
  assert.ok(!hidden.servers[0].ice[0].id)
  assert.equal(hidden.log.at(-1), 'Boomerang targets HQ · ice 1')

  play(g.rez(ice))
  put(g, 'botulus')
  put(g, 'botulus')
  const a = rez(g, 'trieste_model_bioroids', 'new')
  const b = rez(g, 'trieste_model_bioroids', 'new')
  const sources = () => g.project('runner').choices?.filter(c => c.card === ice.uid).map(c => c.source)
  assert.deepEqual(sources(), [boom.uid, a.uid, b.uid])
  assert.equal(g.project('runner').servers[0].ice[0].hosted?.length, 2)
  const effect = () => g.project('runner').choices?.find(c => c.source === boom.uid)?.effect
  assert.match(effect()!, /can’t break/)
  play(derez(g, a))
  assert.deepEqual(sources(), [boom.uid, b.uid])
  const other = rez(g, 'tyr', 'rd')
  play(g.rez(a), d => pick(d, other))
  assert.deepEqual(sources(), [boom.uid, b.uid])
  assert.equal(g.project('corp').choices?.find(c => c.source === a.uid)?.card, other.uid)
  play(derez(g, b))
  assert.match(effect()!, /break up to 2/)
  play(g.trash(ice))
  play(g.install(ice, 'hq', Infinity))
  assert.deepEqual(sources(), [])
})

test('Hafrún outlives its source. Reinstalling the target from the heap ends the restriction', () => {
  const g = fixture()
  const ice = put(g, 'hafrun', 'hq')
  const tool = put(g, 'cleaver')
  const inner = rez(g, 'palisade', 'rd')
  add(g, 'hedge_fund')
  const r = run(g, ice)
  play(g.rez(ice))
  play(g.trash(ice))
  r.ice = inner
  r.subs = g.subs(inner).map(s => ({ ...s, broken: false, fired: false }))
  play(g.breakSubs(tool, 1, true))
  assert.equal(r.subs[0].broken, false)
  assert.equal(g.project('runner').choices?.[0].card, tool.uid)
  const lock = () => blockedBreaks(g, tool, 'encounter-ice').find(o => o.kind === 'break')?.reason
  assert.deepEqual(cardMention(lock(), ice.card), cardName(ice))
  play(g.trash(tool))
  play(g.install(tool))
  assert.equal(g.project('corp').choices, undefined)
  assert.equal(cardMention(lock(), ice.card), undefined)
  play(g.breakSubs(tool, 1, true))
  assert.equal(r.subs[0].broken, true)
})

test('Printed and counter-funded breaks check the ice subtype before citing an external lock', () => {
  const g = fixture()
  const ice = rez(g, 'bran_1_0'), carmen = put(g, 'carmen'), revolver = put(g, 'revolver')
  rez(g, 'trieste_model_bioroids', 'new')
  const phase = 'encounter-ice'
  run(g, ice).phase = phase
  const breaks = [
    ...blockedBreaks(g, carmen, phase),
    ...def(revolver).abilities!.unavailable(g, revolver, 'runner', phase),
  ].filter(o => o.kind === 'break')
  assert.equal(breaks.length, 3)
  for (const action of breaks) assert.equal(english(action.reason), 'Wrong ice subtype.')
})

test('A break linked to another ice reports the link before a general ban on non-icebreakers', () => {
  const g = fixture()
  rez(g, 'palisade')
  const tools = ['boomerang', 'botulus', 'slap_vandal'].map(id => put(g, id))
  const other = rez(g, 'palisade', 'rd')
  play(g.play(add(g, 'next_activation_command')))
  const phase = 'encounter-ice'
  run(g, other).phase = phase
  for (const p of tools) {
    const reason = def(p).abilities!.unavailable(g, p, 'runner', phase)[0].reason
    assert.equal(english(reason), p.host ? 'Only on the ice hosting this card.' : 'Only on the chosen ice.')
  }
})

test('Trieste and NEXT block different break abilities. The break tooltip follows the active restriction', () => {
  const g = fixture()
  const ice = rez(g, 'ansel_1_0'), blade = put(g, 'carmen'), tool = put(g, 'boomerang')
  const trieste = rez(g, 'trieste_model_bioroids', 'new')
  const next = add(g, 'next_activation_command')
  play(g.play(next))
  const phase = 'encounter-ice'
  run(g, ice).phase = phase
  const toolReason = () => def(tool).abilities!.unavailable(g, tool, 'runner', phase)[0].reason
  const bladeReason = () => blockedBreaks(g, blade, phase).find(o => o.kind === 'break')?.reason
  assert.deepEqual(cardMention(toolReason(), trieste.card), cardName(trieste))
  assert.deepEqual(cardMention(bladeReason(), trieste.card), cardName(trieste))
  // Trieste affects Runner cards only. NEXT also blocks the ice's own ability.
  const self = blockedBreaks(g, ice, phase)[0].reason
  assert.deepEqual(cardMention(self, next.card), cardName(next))
  assert.equal(cardMention(self, trieste.card), undefined)

  play(derez(g, trieste))
  assert.deepEqual(toolReason(), self)
  const strength = bladeReason()!
  assert.deepEqual(cardMention(strength, next.card), cardName(next))
  assert.equal(cardMention(strength, ice.card), undefined)
  assert.match(english(strength), /Requires strength 6/)
  g.boost(blade, g.strength(ice) - g.strength(blade))
  assert.equal(bladeReason(), undefined, 'NEXT still allows an icebreaker at matching strength')
})

test('Bankhar’s declaration belongs to that installation, even with a same-turn heap install', () => {
  const g = fixture()
  const bankhar = put(g, 'tsakhia_bankhar_gantulga')
  const ice = rez(g, 'palisade')
  play(g.emit('turnStart'), d => pick(d, 'HQ'))
  assert.equal(g.project('corp').choices?.[0].server, 'hq')
  play(g.trash(bankhar))
  play(g.install(bankhar))
  assert.equal(g.project('runner').choices, undefined)
  const r = run(g, ice)
  play(g.encounterIce(ice))
  assert.ok(r.ended)
})

test('The secret Méliès campus belongs only to Corp and full-information frames until the identity flips', () => {
  const frames = [0, 2].map(i => {
    const g = table(true)
    identity(g, 'melies_u_only_the_brightest')
    play(g.emit('turnEnd'), () => i)
    const frame = g.frame()
    assert.equal(frame.corp.choices?.[0].server, i ? 'archives' : 'hq')
    assert.deepEqual(frame.omni?.choices, frame.corp.choices)
    assert.equal(frame.spectator?.choices, undefined)
    assert.equal(frame.runner.choices, undefined)
    g.active = 'runner'
    run(g)
    play(g.emit('success'))
    assert.equal(g.project('corp').choices, undefined)
    assert.equal(g.project('spectator').corp.identity.face, i + 1)
    return frame
  })
  assert.deepEqual(frames[0].runner, frames[1].runner)
  assert.deepEqual(frames[0].spectator, frames[1].spectator)
})

test('Pelangi and Engram Flush show both declared types only during that encounter', () => {
  const g = fixture(), ice = rez(g, 'engram_flush'), pelangi = put(g, 'pelangi')
  add(g, 'sure_gamble')
  run(g, ice)
  let seen = false
  play(g.encounterIce(ice), d => {
    if (d.phase !== 'encounter-ice') return next(d)
    const index = d.options.findIndex(a => a.card === pelangi.uid)
    if (index >= 0) return index
    const choices = g.project('corp').choices!
    assert.equal(choices.find(c => c.source === ice.uid)?.value, 'event')
    const added = choices.find(c => c.source === pelangi.uid)!
    assert.equal(added.value, 'barrier')
    assert.deepEqual(added.valueMessage, { key: 'barrier' })
    assert.deepEqual(added.effectMessage, {
      key: 'This ice gains {0} for this encounter.', args: { 0: added.valueMessage },
    })
    assert.equal(added.card, ice.uid)
    seen = true
    return next(d)
  })
  assert.ok(seen)
  assert.equal(g.project('corp').choices, undefined)
})
