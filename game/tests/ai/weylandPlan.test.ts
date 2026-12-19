import test from 'node:test'
import assert from 'node:assert/strict'
import { fixture, put, play, add, rez } from '../rulings/rigCases.ts'
import { scored } from '../rulings/corpRulingsHelpers.ts'
import { hardPilot } from './pilot.ts'

const blue = 'blue_sun_powering_the_future'
const jemison = 'jemison_astronautics_sacrifice_audacity_success'

test('Jemison sets up Oberth, installs the agenda, then forfeits only the cheaper score', () => {
  const g = fixture(jemison)
  g.active = 'corp'
  g.corp.clicks = 3
  const large = scored(g, 'priority_requisition')
  scored(g, 'hostile_takeover')
  const upgrade = add(g, 'oberth_protocol')
  const target = add(g, 'oaktown_renovation')
  g.corp.credits = 3
  play(g['actionPhase']('corp', g.corp), hardPilot(g, 'corp'))
  assert.ok(upgrade.rezzed)
  assert.deepEqual(g.corp.scored, [large, target])
})

test('Jemison saves Corporate Town until an agenda is ready for the counters', () => {
  const g = fixture(jemison)
  g.active = 'corp'
  scored(g, 'hostile_takeover')
  const tool = put(g, 'corporate_town', 'new')
  const pilot = hardPilot(g, 'corp')
  play(g.window('start-window'), pilot)
  assert.equal(tool.rezzed, false)
  const target = add(g, 'project_atlas')
  g.corp.clicks = 2
  g.corp.credits = 2
  play(g['actionPhase']('corp', g.corp), pilot)
  assert.ok(tool.rezzed)
  assert.equal(target.zone, 'scored')
})

test('Blue Sun installs an otherwise unaffordable wall and recoups the free rez', () => {
  const g = fixture(blue)
  g.active = 'corp'
  const target = add(g, 'curtain_wall')
  add(g, 'oversight_ai')
  const pilot = hardPilot(g, 'corp')
  g.corp.clicks = 2
  g.corp.credits = 1
  play(g['actionPhase']('corp', g.corp), pilot)
  assert.ok(target.rezzed)
  play(g.emit('turnStart'), pilot)
  assert.equal(target.zone, 'hand')
  assert.equal(g.corp.credits, 14)
})

test('Blue Sun returns Adonis before the last payout and leaves ordinary rezzed ice installed', () => {
  const g = fixture(blue)
  g.active = 'corp'
  const wall = rez(g, 'ice_wall', 'hq')
  const campaign = rez(g, 'adonis_campaign', 'new')
  campaign.counters.credit = 3
  play(g.emit('turnStart'), hardPilot(g, 'corp'))
  assert.equal(campaign.zone, 'hand')
  assert.equal(wall.zone, 'installed')
})

test('Blue Sun pairs Crisium on HQ with Off the Grid around the agenda', () => {
  const g = fixture(blue)
  g.active = 'corp'
  g.corp.clicks = 3
  g.corp.credits = 12
  const grid = add(g, 'off_the_grid')
  const shield = add(g, 'crisium_grid')
  const agenda = add(g, 'project_atlas')
  play(g['actionPhase']('corp', g.corp), hardPilot(g, 'corp'))
  assert.equal(shield.server, 'hq')
  assert.equal(grid.server, agenda.server)
  assert.ok(grid.rezzed && shield.rezzed)
  assert.equal(g.corp.credits, 3)
})
