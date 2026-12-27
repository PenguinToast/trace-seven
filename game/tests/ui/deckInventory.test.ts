import { examples } from './examples.ts'
import test from 'node:test'
import assert from 'node:assert/strict'
import { knownLocations, remainingCards } from '../../ui/table/deckInventory.ts'

const samples = examples('deckInventory')

test('R&D counts exclude both score areas and follow set-aside cards and returns regardless of deck order', () => {
  const list = samples.view('counts-exclude-both-score-areas/list').decklist!
  const remaining = (index: number) => remainingCards(samples.view('counts-exclude-both-score-areas/remaining', index), 'corp', list)
  const expected = { behold: 1, hedge_fund: 2, offworld_office: 1 }
  assert.deepEqual(remaining(0), expected)
  assert.deepEqual(remaining(1), { hedge_fund: 2, offworld_office: 1 })
  assert.deepEqual(remaining(2), expected)
  assert.equal(remainingCards(samples.view('counts-exclude-both-score-areas/corp'), 'corp', { ...list, hedge_fund: 2 }), undefined)
})

test('Stack counts exclude programs hosted on concealed ice and are private even with an empty grip', () => {
  const v = samples.view('stack-counts-exclude-programs-hosted/runner')
  assert.ok(v.servers.some(s => s.ice.some(f => !f.id && f.hosted?.[0]?.id === 'physarum_entangler')))
  assert.deepEqual(remainingCards(v, 'runner', v.decklist), { physarum_entangler: 1, sure_gamble: 1 })
  const opponent = samples.view('stack-counts-exclude-programs-hosted/opponent')
  assert.equal(remainingCards(opponent, 'runner', v.decklist), undefined)
  const hosted = knownLocations(opponent, 'runner', v.decklist!).get('physarum_entangler')
  assert.equal(hosted?.length, 1)
  assert.equal(hosted?.[0].zone, 'hosted')
})

test('Accessing Behold! leaves it in R&D and never gives the Runner a Corp inventory', () => {
  const run = samples.view('accessing-behold-leaves-and-never/run').actions.find(a => a.kind === 'run' && a.server === 'rd')!
  assert.ok(run)
  const v = samples.view('accessing-behold-leaves-and-never/corp')
  assert.equal(v.focus?.id, 'behold')
  assert.deepEqual(remainingCards(v, 'corp', v.decklist), { behold: 1, hedge_fund: 2, offworld_office: 1 })
  assert.equal(remainingCards(samples.view('accessing-behold-leaves-and-never/runner'), 'corp', v.decklist), undefined)
})

test('the opponent list locates only currently disclosed copies, across both score areas and outside the game', () => {
  const list = samples.view('the-opponent-list-locates-only/list').decklist!
  const locations = (index: number) => knownLocations(samples.view('the-opponent-list-locates-only/locations', index), 'corp', list)
  assert.deepEqual(locations(0).get('offworld_office'), [{ zone: 'scored' }, { zone: 'stolen' }])
  assert.equal(locations(1).has('nico_campaign'), false)
  const visible = locations(2).get('palisade') ?? []
  assert.deepEqual(locations(3).get('palisade'), [...visible, { zone: 'installed', server: 'HQ', ice: true }])
  assert.deepEqual(locations(4).get('palisade') ?? [], visible)
  assert.equal(locations(5).has('hedge_fund'), false)
  assert.deepEqual(locations(6).get('hedge_fund'), [{ zone: 'aside' }])
  assert.deepEqual(locations(7).get('hedge_fund'), [{ zone: 'resolving' }])
  assert.deepEqual(locations(8).get('hedge_fund'), [{ zone: 'removed' }])
})

test('temporary HQ disclosure expires and duplicate references do not locate another copy', () => {
  const list = samples.view('temporary-disclosure-expires-and-duplicate/list').decklist!
  const v = samples.view('temporary-disclosure-expires-and-duplicate/runner')
  const revealed = { uid: 'accessed', id: 'hedge_fund' }
  v.focus = revealed
  const found = () => knownLocations(v, 'corp', list).get('hedge_fund')
  assert.equal(found(), undefined)
  v.corp.hand = [revealed, revealed]
  assert.deepEqual(found(), [{ zone: 'hand' }])
  v.corp.hand = [{ uid: 'hidden-0' }]
  assert.equal(found(), undefined)
})
