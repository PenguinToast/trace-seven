import test from 'node:test'
import assert from 'node:assert/strict'
import { traceOffers } from '../../ui/table/traceBids.ts'

test('Match uses the legal amount and original key even if the spend menu is reordered', () => {
  const bid = { id: 'winchester', uid: 'ice', base: 3, link: 1, corp: 2, consequence: 'End the run' }
  const menu = [5, 4, 3, 2, 1, 0].map((mode, i) => ({ key: 'a' + i, mode, label: '', kind: 'choice' }))
  assert.equal(traceOffers(bid, menu).match, menu[1])
  assert.equal(traceOffers(bid, menu.slice(2)).match, undefined)
  assert.equal(traceOffers({ ...bid, link: 6 }, menu).match, menu[5])
  assert.equal(traceOffers({ ...bid, corp: undefined }, menu).match, undefined)
})
