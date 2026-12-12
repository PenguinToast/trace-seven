import assert from 'node:assert/strict'
import test from 'node:test'
import { cards } from '../../catalog.ts'
import * as L from '../../engine/logMessages.ts'
import { displayLog } from '../../ui/i18n/log.ts'
import { legacyLog } from '../../engine/legacyLog.ts'
import { mappedReplayMessage } from '../../engine/replayPhraseMap.ts'
import { legacyMessage } from '../../engine/legacyMessages.ts'
import { language } from '../../ui/i18n/translator.ts'
import traditional from '../../data/languages/zh-Hant.json' with { type: 'json' }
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

test('Translations may reorder public log targets and costs without changing their links or exposing hidden cards', () => {
  const phrases: Record<string, string> = {
    'Corp rezzes {card} for {credits}': 'Die Corp zahlt {credits} für {card}',
    '{n} credits': '{n} Credits',
    'Corp installs ice protecting {server}': 'Die Corp schützt {server} mit Ice',
    'Server {n}': 'Server {n}',
    'Runner reveals {card}': '{card} aufgedeckt',
  }
  const de = language('de', phrases)
  const original = legacyLog('Corp rezzes Palisade for 3 credits')
  const rendered = displayLog(original, de)
  assert.equal(rendered.map(p => p.text).join(''), 'Die Corp zahlt 3 Credits für Palisade')
  assert.equal(rendered[1].kind, 'credits')
  assert.deepEqual(rendered[1].symbol, { icon: 'credits', unit: 'credit', amount: '3' })
  assert.equal(rendered.at(-1)?.id, 'palisade')
  assert.equal(original.raw, 'Corp rezzes Palisade for 3 credits')
  const hidden = displayLog(legacyLog('Corp installs ice protecting Server 4'), de)
  assert.equal(hidden.map(p => p.text).join(''), 'Die Corp schützt Server 4 mit Ice')
  assert(!hidden.some(p => p.id))
  const list = displayLog(legacyLog('Runner reveals Daeg, First Net-Cat, Cleaver'), de)
  assert.deepEqual(list.filter(p => p.id).map(p => p.id), ['daeg_first_net_cat', 'cleaver'])
  phrases['Corp rezzes {card} for {credits}'] = '{card} {card}'
  const safe = displayLog(original, language('de', phrases))
  assert.equal(safe.map(p => p.text).join(''), 'Corp rezzes Palisade for 3 Credits')
  assert.deepEqual(safe.filter(p => p.id).map(p => p.id), ['palisade'])
})

test('Nested effects and legacy events keep their public links and costs when translated', () => {
  const zh = language('zh-Hant', traditional)
  const render = (s: string) => displayLog(legacyLog(s), zh)
  const nested = render('ZATO City Grid targets Do 1 net damage. Give the Runner 1 tag.')
  assert.equal(nested.find(p => p.id)?.id, 'zato_city_grid')
  assert.deepEqual(nested.filter(p => p.kind !== 'text').map(p => p.kind), ['card', 'damage', 'tags'])
  assert.doesNotMatch(nested.map(p => p.text).join(''), /[a-z{}]/i)
  const cost = render('Runner can’t pay 1 click to run Server 5')
  assert.equal(cost.find(p => p.kind === 'server')?.text, zh.t('Server {n}', { n: 5 }))
  assert.match(cost.find(p => p.kind === 'clicks')!.text, /1/)
  assert.deepEqual(render('Corp trashes Palisade').filter(p => p.id).map(p => p.id), ['palisade'])
  assert(!render('Trashed a facedown card').some(p => p.id))
  assert.equal(render('Turn 0 · runner').map(p => p.text).join(''), zh.t('Turn {0}', { 0: 0 }) + ' · ' + zh.t('Runner'))
})

test('Replay and rewind decisions retain public action costs, numbered subroutines and compound choices', () => {
  const zh = language('zh-Hant', traditional)
  const play = 'Play Hedge Fund 5₡'
  const caption = mappedReplayMessage(legacyMessage(play), 'caption')
  assert.equal(language('en').translate(caption), play)
  assert.match(zh.translate(caption), /對沖基金.*5₡/)
  const sub = zh.translate(legacyMessage('Break a subroutine · #1 ↳ Do 1 net damage.'))
  assert.match(sub, /#1 ↳ .*1/)
  assert.doesNotMatch(sub, /[a-z{}]/i)
  const choice = 'Remove · recycle cards and advance'
  assert.equal(zh.translate(legacyMessage('Choose · ' + choice)), zh.t('Choose') + ' · ' + zh.t(choice))
  const revealed = 'Top of stack · Daeg, First Net-Cat, Cleaver'
  assert.equal(zh.translate(legacyMessage(revealed)), displayLog(legacyLog(revealed), zh).map(p => p.text).join(''))
})

test('Live receipts use their own message, highlights and public links even when the transcript changes', () => {
  const zh = language('zh-Hant', traditional)
  const entry = L.line('corp', 'ice', L.text('Corp rezzes {card} for {credits}', {
    card: L.card(cards.palisade), credits: L.credits(3),
  }))
  const parts = displayLog({ ...entry, raw: 'Runner takes 1 tag · Ping' }, zh)
  assert.deepEqual(parts.filter(p => p.id).map(p => p.id), ['palisade'])
  assert.equal(parts.find(p => p.kind === 'credits')?.text, zh.translate(L.credits(3)))
  assert.deepEqual(parts.find(p => p.kind === 'credits')?.symbol, { icon: 'credits', unit: 'credit', amount: '3' })
  assert.equal(parts.map(p => p.text).join(''), zh.translate(entry.message))
  assert.ok(!parts.some(p => p.kind === 'tags'))
  assert.ok(L.validLog(entry, entry.raw))
  assert.equal(L.validLog({ ...entry }, 'Runner takes 1 tag · Ping'), false)
  assert.ok(!L.validLog({ ...entry, id: 'ping' }, entry.raw))
  assert.ok(!L.validLog({ ...entry, message: { ...entry.message, hidden: 'Ping' } }, entry.raw))
})
