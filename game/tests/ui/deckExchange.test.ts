import assert from 'node:assert/strict'
import test from 'node:test'
import { deckEndpoint, fetchDeck, isRetekiEndpoint, readDeck } from '../../ui/deckExchange.ts'
import { cardLanguage } from '../../ui/i18n/cards.ts'
import { language } from '../../ui/i18n/translator.ts'
import { cards, deckIssues, decks } from '../../catalog.ts'
import { MessageError } from '../../engine/messageError.ts'
import { importProblem } from '../../ui/workshop/messages.ts'
import zhPack from '../../data/languages/zh-Hant.json' with { type: 'json' }

test('Deck diagnostics distinguish card titles from commands and pasted input', () => {
  const zh = language('zh-Hant', zhPack)
  const title = zh.name('Take a Dive')!
  const issues = deckIssues({ ...decks['starter-runner'], format: 'standard', cards: { take_a_dive: 4 } })
  const quantity = issues.find(issue => issue.key.includes('quantity'))!
  assert.ok(zh.translate(JSON.parse(JSON.stringify(quantity))).includes(title))
  function problem(line: string) {
    try { readDeck(cards[decks['starter-runner'].identity].title + '\n' + line, 'standard') }
    catch (e) {
      assert.ok(e instanceof MessageError)
      return importProblem(e.detail, zh)
    }
    assert.fail('Expected invalid import')
  }
  assert.ok(problem('0x Take a Dive').includes(title))
  const pasted = 'Play Hedge Fund · $& {0}'
  assert.equal(problem(pasted), zh.t('Unknown card') + ' · ' + pasted)
})

test('Nameless imports use the localized identity while explicit deck names stay literal', () => {
  const zh = cardLanguage('zh-Hant').card
  const list = 'Weyland Consortium: Built to Last\n4x Hedge Fund'
  const deck = readDeck(list, 'standard', '', zh)
  assert.deepEqual(deck, readDeck('{"cards":{"30059":1,"30075":4}}', 'standard', '', zh))
  assert.doesNotMatch(deck.name, /Weyland|Built to Last|imported/)
  assert.equal(readDeck('Hedge Fund\n' + list, 'standard', '', zh).name, 'Hedge Fund')
})

test('Published and shared deck links request only the public NetrunnerDB deck ID', () => {
  const root = 'https://netrunnerdb.com/api/2.0/public/'
  const uuid = '9cc37751-7395-4dd2-a495-a7b4a1cb4e00'
  for (const input of ['99237', 'netrunnerdb.com/decklist/99237', root + 'decklist/99237',
    'http://www.netrunnerdb.com/fr/decklist/99237/title-ignored/?query=ignored#comments']) {
    assert.equal(deckEndpoint(input), root + 'decklist/99237')
  }
  assert.equal(deckEndpoint('https://netrunnerdb.com/en/decklist/' + uuid + '/title'), root + 'decklist/' + uuid)
  for (const path of ['/en/deck/view/', '/deck/edit/', '/api/2.0/public/deck/']) {
    assert.equal(deckEndpoint('https://netrunnerdb.com' + path + uuid), root + 'deck/' + uuid)
  }
  assert.equal(deckEndpoint('netrunnerdb.com/deck/view/123'), root + 'deck/123')
  for (const input of ['https://other.example/decklist/123', 'https://netrunnerdb.com.other.example/decklist/123',
    'https://user@netrunnerdb.com/decklist/1', 'https://netrunnerdb.com:999/decklist/123',
    'https://netrunnerdb.com/en/card/30001', 'https://netrunnerdb.com/en/deck/view/1%2F2']) {
    assert.throws(() => deckEndpoint(input), /NetrunnerDB/)
  }
  assert.equal(deckEndpoint('https://netrunnerdb.com/en/decklist/99237\n1x Sure Gamble'), undefined)
})

test('RetekiDB requires an explicit HTTPS published list and drops everything except its ID', () => {
  const origin = 'https://nrdb.reteki.fun/'
  const endpoint = origin + 'api/2.0/public/decklist/15'
  for (const link of [origin + 'en/decklist/15/-preconstructed-hb-fast-advance/?token=secret#comments',
    origin + 'decklist/15', endpoint]) assert.equal(deckEndpoint(link), endpoint)
  assert.ok(isRetekiEndpoint(endpoint))
  assert.ok(!isRetekiEndpoint(deckEndpoint('15')!))
  for (const link of ['http://nrdb.reteki.fun/decklist/15', 'https://nrdb.reteki.fun.example/decklist/15',
    'https://user@nrdb.reteki.fun/decklist/15', 'https://nrdb.reteki.fun:999/decklist/15',
    origin + 'en/deck/view/15', origin + 'api/2.0/public/deck/15', origin + 'api/2.0/private/decklist/15',
    origin + 'decklist/15%2F2', origin + 'private/../decklist/15']) {
    assert.throws(() => deckEndpoint(link))
    assert.ok(!isRetekiEndpoint(link))
  }
})

test('Only a published RetekiDB response assigns shared printing numbers to patches', async t => {
  const format = 'history:reboot-new_normal:'
  const signal = new AbortController().signal
  const quantities: Record<string, number> = { '01017': 1, '01018': 3, '01050': 2 }
  const payload = { data: [{ name: 'Gabriel', cards: quantities }] }
  const request = t.mock.method(globalThis, 'fetch', async () => Response.json(payload))
  const reteki = deckEndpoint('https://nrdb.reteki.fun/en/decklist/10')!
  await assert.rejects(fetchDeck(reteki + '?token=secret', format, signal))
  assert.equal(request.mock.callCount(), 0)
  const original = await fetchDeck(deckEndpoint('10')!, format, signal)
  assert.equal(original.identity, 'gabriel_santiago_consummate_professional')
  assert.deepEqual(original.cards, { account_siphon: 3, sure_gamble: 2 })
  assert.deepEqual(readDeck(JSON.stringify(payload), format), original)

  quantities['50001'] = 2
  quantities['50007'] = 1
  const patched = await fetchDeck(reteki, format, signal)
  assert.equal(patched.identity, 'reboot_gabriel_santiago_consummate_professional')
  assert.deepEqual(patched.cards, { reboot_account_siphon: 3, sure_gamble: 2, reboot_molotov: 2, high_stakes_job: 1 })
  // An ordinary printing or an internal patch number cannot fill a missing RetekiDB entry.
  quantities['30030'] = 1
  quantities[cards.reboot_account_siphon.code] = 1
  await assert.rejects(fetchDeck(reteki, format, signal), /Unknown card · 30030, 71018/)
})

test('Local text and API files use the selected format and retain invalid drafts for repairs', () => {
  const deck = readDeck('{"name":"Try me","cards":{"30059":1,"30075":4}}', 'startup')
  const text = readDeck('Try me\nWeyland Consortium: Built to Last\n4x Hedge Fund', 'startup')
  assert.deepEqual(deck, text)
  assert.equal(deck.format, 'startup')
  assert.equal(deck.cards.hedge_fund, 4)
  assert.equal(readDeck('Weyland Consortium: Built to Last\n4x Hedge Fund', 'open', 'Late shift.txt').name, 'Late shift')
  assert.throws(() => readDeck('{"name":', 'standard'), /JSON/)
})
