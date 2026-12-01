import assert from 'node:assert/strict'
import test from 'node:test'
import { cards } from '../../catalog.ts'
import { identityReminder } from '../../ui/table/identityReminders.ts'
import { fixture, play } from '../rulings/rigCases.ts'

test('Each identity face has its own playable reminder, including alternatives for the ability button', () => {
  for (const card of Object.values(cards).filter(c => c.type === 'identity')) {
    const { id, side } = card
    const game = side === 'corp' ? fixture(id) : fixture(undefined, id)
    const seen = { short: new Set<string>(), wide: new Set<string>() }
    for (const [index, face] of [card, ...card.faces].entries()) {
      game[side].identity.marks.face = index
      const seat = game.project(side)[side]
      const cue = identityReminder(seat.identity)
      assert.ok(cue?.short && cue.wide, face.title)
      for (const size of ['short', 'wide'] as const) {
        assert.ok(!seen[size].has(cue[size]), 'A flip must change the ' + size + ' reminder for ' + face.title)
        seen[size].add(cue[size])
      }
      if (seat.identityAbility) {
        assert.ok(cue.owner && cue.owner !== seat.identityAbility.caption, face.title)
        assert.ok(cue.ownerShort && cue.ownerShort !== seat.identityAbility.caption, face.title)
        assert.ok(!cue.passiveRow, 'An action and a passive status share one slot on ' + face.title)
      }
    }
    assert.equal(identityReminder({ id, face: card.faces.length + 1 }), undefined)
  }
})

test('A secret Méliès campus cannot change the public reminder until the first successful central run', () => {
  const id = 'melies_u_only_the_brightest'
  for (const [index, name] of ['HQ', 'R&D', 'Archives'].entries()) {
    const game = fixture(id)
    const read = () => identityReminder(game.project('runner').corp.identity)
    const before = read()
    game.active = 'corp'
    play(game.emit('turnEnd'), () => index)
    assert.equal(read(), before)
    game.active = 'runner'
    play(game.makeRun('hq'))
    assert.ok(read()?.wide.includes(name) && read()?.short.includes(name), name)
    play(game.emit('turnEnd'))
    assert.equal(read(), before)
  }
})
