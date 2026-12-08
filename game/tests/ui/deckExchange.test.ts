import assert from 'node:assert/strict'
import test from 'node:test'
import { deckEndpoint, readDeck } from '../../ui/deckExchange.ts'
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

test('Local text and API files use the selected format and retain invalid drafts for repairs', () => {
  const deck = readDeck('{"name":"Try me","cards":{"30059":1,"30075":4}}', 'startup')
  const text = readDeck('Try me\nWeyland Consortium: Built to Last\n4x Hedge Fund', 'startup')
  assert.deepEqual(deck, text)
  assert.equal(deck.format, 'startup')
  assert.equal(deck.cards.hedge_fund, 4)
  assert.equal(readDeck('Weyland Consortium: Built to Last\n4x Hedge Fund', 'open', 'Late shift.txt').name, 'Late shift')
  assert.throws(() => readDeck('{"name":', 'standard'), /JSON/)
})
