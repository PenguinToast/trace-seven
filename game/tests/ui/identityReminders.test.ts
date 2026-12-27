import { examples } from './examples.ts'
import assert from 'node:assert/strict'
import test from 'node:test'
import { cards } from '../../catalog.ts'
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
        assert.ok(!seen[size].has(cue[size]), 'A flip must change the ' + size + ' reminder for ' + face.title)
        seen[size].add(cue[size])
      }
      if (caption) {
        assert.ok(cue.owner && cue.owner !== caption, face.title)
        assert.ok(cue.ownerShort && cue.ownerShort !== caption, face.title)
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
    assert.ok(read(2)?.wide.includes(name) && read(3)?.short.includes(name), name)
    assert.equal(read(4), before)
  }
})
