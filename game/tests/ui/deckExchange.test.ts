import assert from 'node:assert/strict'
import test from 'node:test'
import { deckEndpoint, readDeck } from '../../ui/deckExchange.ts'
import { cardLanguage } from '../../ui/i18n/cards.ts'
import { language } from '../../ui/i18n/translator.ts'
import { deckIssue, importProblem } from '../../ui/workshop/messages.ts'
import zhPack from '../../data/languages/zh-Hant.json' with { type: 'json' }

test('Deck diagnostics distinguish card titles from commands and pasted input', () => {
  const zh = language('zh-Hant', zhPack)
  const title = zh.name('Take a Dive')!
  assert.equal(deckIssue('Take a Dive is ineligible for Standard.', zh),
    zh.t('{0} is ineligible for {1}.', { 0: title, 1: zh.t('Standard') }))
  assert.equal(deckIssue('Take a Dive is unavailable in this version.', zh),
    zh.t('{0} is unavailable in this version.', { 0: title }))
  assert.equal(deckIssue('Unknown card back', zh), zh.t('Unknown card back'))
  assert.ok(importProblem('Check the quantity for Take a Dive.', zh).includes(title))
  assert.equal(importProblem('Unknown card · Take a Dive', zh), zh.t('Unknown card') + ' · Take a Dive')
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
