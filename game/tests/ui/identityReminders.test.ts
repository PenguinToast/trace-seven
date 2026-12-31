import { examples } from './examples.ts'
import assert from 'node:assert/strict'
import test from 'node:test'
import { cards } from '../../catalog.ts'
import { english } from '../../engine/messages.ts'
import { language } from '../../ui/i18n/translator.ts'
import { identityReminder } from '../../ui/table/identityReminders.ts'

const samples = examples('identityReminders')

// Caption examples exercise the reminder next to the action button.
// Only the disclosed identity and face determine the public reminder.
const captions: Record<string, readonly string[]> = {
  arissana_rocha_nahu_street_artist: ['Install a program'],
  earth_station_sea_headquarters: ['Flip identity'],
  epiphany_analytica_nations_undivided: ['Top 3 · spend 1 power'],
  hyoubu_institute_absolute_clarity: ['Reveal a card'],
  leo_construction_labor_solutions: ['Trash bioroid · end run'],
  synapse_global_faster_than_thought: ['Remove 1 tag · +2₡'],
  topan_ormas_leader: ['Install · suffer 1 meat'],
  virtual_intelligence_p_i_you_can_call_me_vic: ['Draw 1 · −1 tag'],
  jinteki_biotech_life_imagined: ['Flip identity'],
  sync_everything_everywhere: ['Flip identity', 'Flip identity'],
  reboot_jinteki_biotech_life_imagined: ['Flip identity'],
}

test('Each identity face has its own playable reminder, including alternatives for the ability button', () => {
  for (const card of Object.values(cards).filter(c => c.type === 'identity')) {
    const { id } = card
    const seen = { short: new Set<string>(), wide: new Set<string>() }
    for (const [index, face] of [card, ...card.faces].entries()) {
      const caption = captions[id]?.[index]
      const cue = identityReminder({ id, face: index })
      assert.ok(cue?.short && cue.wide, face.title)
      for (const size of ['short', 'wide'] as const) {
        const text = english(cue[size])
        assert.ok(!seen[size].has(text), 'A flip must change the ' + size + ' reminder for ' + face.title)
        seen[size].add(text)
      }
      if (caption) {
        assert.ok(cue.owner && english(cue.owner) !== caption, face.title)
        assert.ok(cue.ownerShort && english(cue.ownerShort) !== caption, face.title)
        assert.ok(!cue.passiveRow, 'An action and a passive status share one slot on ' + face.title)
      }
    }
    assert.equal(identityReminder({ id, face: card.faces.length + 1 }), undefined)
  }
})

test('A secret Méliès campus cannot change the public reminder until the first successful central run', () => {
  const id = 'melies_u_only_the_brightest'
  for (const [index, name] of ['HQ', 'R&D', 'Archives'].entries()) {
    const read = (step: number) => {
      const { identity } = samples.view('secret-campus-cannot-change-the/read', 5 * index + step).corp
      assert.equal(identity.id, id)
      return identityReminder(identity)
    }
    const before = read(0)
    assert.equal(read(1), before)
    for (const message of [read(2)!.wide, read(3)!.short]) {
      assert.ok(english(message).includes(name))
      const parts = language('en').parts(message)
      assert.deepEqual(parts.filter(p => p.kind === 'server').map(p => p.server), [name])
    }
    assert.equal(read(4), before)
  }
})
