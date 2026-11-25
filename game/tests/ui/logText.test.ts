import assert from 'node:assert/strict'
import test from 'node:test'
import { parseLog } from '../../ui/table/logText.ts'

const linked = (line: string) =>
  parseLog(line)
    .parts.filter((part) => part.id)
    .map((p) => p.id)

test('Log references use disclosed names, never a hidden position, ordinary word or partial title', () => {
  assert.deepEqual(linked('Corp advances Server 1 · root 2'), [])
  assert.deepEqual(linked('Trashed a facedown card'), [])
  assert.deepEqual(linked('Runner installs an unknown copy of Conduit'), [])
  assert.deepEqual(linked('Whitespace · End the run.'), ['whitespace'])
  assert.deepEqual(linked('Runner runs R&D · Conduit'), ['conduit'])
  assert.deepEqual(linked('Top of stack · Daeg, First Net-Cat, Cleaver'), ['daeg_first_net_cat', 'cleaver'])
  const back = parseLog('Identity · Earth Station: Ascending to Orbit').parts.at(-1)!
  assert.equal(back.id, 'earth_station_sea_headquarters')
  assert.equal(back.face, 1)
})

test('Subroutine instructions and resolved damage or tags are distinct log events', () => {
  assert.equal(parseLog('Doomscroll · Give the Runner 1 tag.').kind, 'ice')
  assert.equal(parseLog('Runner takes 1 tag').kind, 'tags')
  assert.equal(parseLog('Karunā · Do 2 net damage.').kind, 'ice')
  const hit = parseLog('Runner suffers 1 net damage · Karunā')
  assert.equal(hit.kind, 'damage')
  assert.equal(hit.side, 'runner')
  assert.equal(hit.parts.find((p) => p.kind === 'damage')?.text, '1 net damage')
  assert.equal(hit.parts.at(-1)?.id, 'karuna')
  assert.deepEqual(linked('Runner suffers 1 net damage'), [])
})

test('Tag highlights link only disclosed sources and distinguish a Corp cost from a Runner action', () => {
  const ping = parseLog('Runner takes 1 tag · Ping')
  assert.equal(ping.kind, 'tags')
  assert.equal(ping.tagChange, 'gain')
  assert.equal(ping.parts.at(-1)?.id, 'ping')

  const end = parseLog('Corp uses B-1001 · removes 1 tag to end the run')
  assert.equal(end.kind, 'tags')
  assert.equal(end.side, 'corp')
  assert.equal(end.tagChange, 'loss')
  assert.equal(end.parts.find((part) => part.id)?.id, 'b_1001')
  assert.deepEqual(linked('Runner uses No Free Lunch · removes 1 tag'), ['no_free_lunch'])
  assert.deepEqual(linked('Corp removes 1 tag to rez ice'), [])

  const basic = parseLog('Runner removes 1 tag · 1 click and 2 credits')
  assert.equal(basic.parts[0].text, 'Runner removes ')
  assert.equal(basic.tagChange, 'loss')
  // An older save may have recorded a Corp cost with this same bare line.
  const legacy = parseLog('Runner removes 1 tag')
  assert.equal(legacy.tagChange, 'loss')
  assert.equal(legacy.parts.map((p) => p.text).join(''), 'Runner loses 1 tag')
})
