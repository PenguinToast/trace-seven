import { examples } from './examples.ts'
import assert from 'node:assert/strict'
import test from 'node:test'
import { english } from '../../engine/messages.ts'
import { cards } from '../../catalog.ts'
import { currentRule } from '../../ui/table/currentRules.ts'
import { activeCurrent, activeLockdown } from '../../ui/table/lockdown.ts'

const samples = examples('lockdown')

test('SYNC covers new servers, lasts through the Runner turn and clears when the operation leaves play', () => {
  const p = { uid: 'sUaCutnJ_P4ii2', id: 'sync_rerouting' }
  assert.equal(activeLockdown(samples.view('sync-covers-new-servers-lasts/corp')), undefined)
  const site = { uid: '-zgnpsCwyWYB3F', id: 'nico_campaign', server: 'remote1' }.server!
  const v = samples.view('sync-covers-new-servers-lasts/runner')
  const lockdown = activeLockdown(v)!
  assert.equal(lockdown.face.uid, p.uid)
  assert.deepEqual(lockdown.servers, new Set(['hq', 'rd', 'archives', site]))
  assert.equal(activeLockdown(samples.view('sync-covers-new-servers-lasts/runner2')), undefined)
  assert.deepEqual(activeLockdown(v), lockdown)
})

test('Argus and NEXT follow ice protection even when the Runner cannot see the ice', () => {
  for (const id of ['argus_crackdown', 'next_activation_command']) {
    assert.deepEqual(activeLockdown(samples.view('argus-and-next-follow-ice/runner', Number(id === 'next_activation_command')))!.servers, new Set(['hq']))
    assert.deepEqual(activeLockdown(samples.view('argus-and-next-follow-ice/runner2', Number(id === 'next_activation_command')))!.servers, new Set(['rd']))
  }
})

test('Hyoubu follows only the public server choice of this copy, never a disappeared remote', () => {
  const ice = { uid: '86UT8AlWwvFZes', id: 'whitespace', server: 'remote1' }
  assert.equal(activeLockdown(samples.view('hyoubu-follows-only-the-public/runner'))!.servers.size, 0)
  const v = samples.view('hyoubu-follows-only-the-public/runner2')
  const other = { ...v.choices![0], source: 'old-copy', server: 'hq' }
  const lockdown = activeLockdown({ ...v, choices: [other, ...v.choices!] })!
  assert.deepEqual(lockdown.servers, new Set([ice.server]))
  assert.match(english(lockdown.trigger), /Server 1/)
  assert.equal(activeLockdown(samples.view('hyoubu-follows-only-the-public/runner3'))!.servers.size, 0)
})

test('NAPD warns about the steal cost without marking the location of agendas in either seat', () => {
  const lockdown = activeLockdown(samples.view('napd-warns-about-the-steal/lockdown'))!
  assert.equal(lockdown.servers.size, 0)
  assert.deepEqual(activeLockdown(samples.view('napd-warns-about-the-steal/corp')), lockdown)
})

test('Each Current has a reminder and both seats see the steal tax for the active printing', () => {
  for (const card of Object.values(cards)) {
    if (card.subtypes.includes('current')) assert.ok(currentRule(card.id), card.id)
  }
  for (const id of ['predictive_algorithm', 'reboot_predictive_algorithm']) {
    const reboot = id === 'reboot_predictive_algorithm'
    for (const seat of ['corp', 'runner'] as const) {
      const shown = activeCurrent(samples.view('each-current-has-reminder-and/shown', (reboot ? 2 : 0) + Number(seat === 'runner')))!
      assert.equal(shown.id, id)
      assert.equal(currentRule(shown.id!)[1].args?.[0], reboot ? 3 : 2)
    }
  }
})
