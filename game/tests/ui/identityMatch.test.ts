import assert from 'node:assert/strict'
import test from 'node:test'
import { cards } from '../../catalog.ts'
import { identityMatch } from '../../ui/workshop/identityMatch.ts'

test('Editorial Division highlights search targets, excluding agendas that cause bad publicity', () => {
  const editorial = 'editorial_division_ad_nihilum'
  assert.deepEqual(identityMatch(editorial, cards.bring_them_home), ['black ops'])
  assert.deepEqual(identityMatch(editorial, cards.active_policing), ['gray ops'])
  assert.deepEqual(identityMatch(editorial, cards.grubber), ['liability'])
  assert.deepEqual(identityMatch(editorial, cards.witch_hunt), [])
  assert.deepEqual(identityMatch(editorial, cards.hedge_fund), [])
})

test('Corp identities can use different printed traits of the same card', () => {
  const leo = 'leo_construction_labor_solutions'
  assert.deepEqual(identityMatch(leo, cards.tyr), ['bioroid'])
  assert.deepEqual(identityMatch('thunderbolt_armaments_peace_through_power', cards.tyr), ['ap', 'destroyer'])
  assert.deepEqual(identityMatch('haas_bioroid_precision_design', cards.tyr), [])
  assert.deepEqual(identityMatch(leo, cards.b_1001), ['bioroid'])
  assert.deepEqual(identityMatch(leo, cards.isaac_liberdade), ['bioroid'])
  assert.deepEqual(identityMatch(leo, cards.mercury_chrome_libertador), [])
  assert.deepEqual(identityMatch('nuvem_sa_law_of_the_land', cards.eminent_domain), ['expendable'])
  assert.deepEqual(identityMatch('nuvem_sa_law_of_the_land', cards.bring_them_home), ['operation'])
})

test('Runner identity highlights respect installable types and the distinction between Job resources and events', () => {
  const az = 'az_mccaffrey_mechanical_prodigy'
  const pessoa = 'sebastiao_souza_pessoa_activist_organizer'
  const muslihat = 'muslihat_multifarious_marketeer'
  const arissana = 'arissana_rocha_nahu_street_artist'
  assert.deepEqual(identityMatch(az, cards.dzmz_optimizer), ['hardware'])
  assert.deepEqual(identityMatch(az, cards.info_bounty), ['job'])
  assert.deepEqual(identityMatch(az, cards.spec_work), [])
  assert.deepEqual(identityMatch(az, cards.arruaceiras_crew), ['connection'])
  assert.deepEqual(identityMatch(pessoa, cards.arruaceiras_crew), ['connection'])
  assert.deepEqual(identityMatch(pessoa, cards.info_bounty), [])
  assert.deepEqual(identityMatch(muslihat, cards.aircheck), ['run'])
  assert.deepEqual(identityMatch(muslihat, cards.cleaver), ['icebreaker'])
  assert.deepEqual(identityMatch(arissana, cards.cleaver), ['program'])
  assert.deepEqual(identityMatch(arissana, cards.botulus), ['program', 'trojan'])
})
