import assert from 'node:assert/strict'
import { pack } from './languagePack.ts'
import test from 'node:test'
import { lampadesTrash } from '../../engine/lampades.ts'
import { cards } from '../../catalog.ts'
import {
  choiceLabel, gainedTypes, iceKinds, primaryIceSets, pumpCounters, stealthChanges, trashTypes, type ChoiceMessage,
} from '../../engine/gameplayMessages.ts'
import { cardAlias, cardName, english, joinMessages, labeled, msg, named } from '../../engine/messages.ts'
import cardCaptions from '../../data/legacyCardCaptions.json' with { type: 'json' }
import { replayCaption } from '../../engine/promoteReplay.ts'
import { displayLog } from '../../ui/i18n/log.ts'
import { legacyLog } from '../../engine/legacyLog.ts'
import { legacyMessage } from '../../engine/legacyMessages.ts'
import { mappedReplayMessage } from '../../engine/replayPhraseMap.ts'
import { moveMessage, readPlaybackMove } from '../../engine/playbackMove.ts'
import { translated } from '../../ui/i18n/messages.ts'
import { language } from '../../ui/i18n/translator.ts'
import { breakerPairs } from '../../ui/table/breakerPairs.ts'
import { breakerAdvice, lessonAdvice } from '../../ui/table/discardAdvice.ts'
import { parseLog } from '../../ui/table/logText.ts'

const corp = Object.values(cards).filter(c => c.side === 'corp')
const prices = new Set(corp.flatMap(c => c.cost === null ? [] : [c.cost]))

test('a sealed wager names the stake, including zero, without claiming a trace or a payment', () => {
  const label = (wire: unknown) => english(moveMessage(readPlaybackMove(wire)))
  const bid = { kind: 'bid', actor: 'runner', credits: 0 }
  for (const [contest, id, title] of [
    ['parity', 'push_your_luck', 'Push Your Luck'], ['exact', 'rigged_results', 'Rigged Results'],
  ]) {
    const stake = { ...bid, contest, source: { id } }
    assert.equal(label(stake), title + ' · Secret bid · 0₡')
    assert.throws(() => label({ ...stake, actor: 'corp' }))
  }
  assert.equal(label({ ...bid, contest: 'psi' }), 'Psi game · 0₡')
  assert.equal(label({ ...bid, contest: 'trace' }), 'Boost link · 0₡')
  assert.throws(() => label({ ...bid, contest: 'guess' }))
})

test('only named trigger orders can carry a localized instruction, while plain archived references remain readable', () => {
  const label = (wire: unknown) => english(moveMessage(readPlaybackMove(wire)))
  const source = { id: 'algo_trading', uid: 'fund' }
  const order = { kind: 'order', actor: 'runner', deck: false }
  const part = (message: ReturnType<typeof msg>) => ({
    ...source, instruction: joinMessages([cardName(cards.algo_trading), message]),
  })
  const deposit = part(msg('Credit pool'))
  const interest = part(msg('Place {0}₡', 2))
  assert.equal(label({ ...order, targets: [source] }), 'Resolve in order · Algo Trading')
  const targets = [interest, { ...deposit, future: true }]
  assert.equal(label({ ...order, targets }), 'Resolve in order · Algo Trading · Place 2₡ → Algo Trading · Credit pool')
  for (const invalid of [
    { ...order, deck: true, targets },
    { kind: 'select', actor: 'runner', targets },
    { ...order, targets: [{ hidden: true, instruction: interest.instruction }] },
    { ...order, targets: [{ ...interest, id: 'daily_casts' }] },
    { ...order, targets: [{ ...interest, instruction: { key: 'Place {0}₡' } }] },
  ]) assert.throws(() => label(invalid))
})

test('a localized reply preserves zero and cannot annotate a hidden, ambiguous or private decision', () => {
  const label = (wire: unknown) => english(moveMessage(readPlaybackMove(wire)))
  const choice = { kind: 'choice', actor: 'runner', amount: 0 }
  const paid = { ...choice, source: { id: 'algo_trading' }, instruction: msg('Place {0}₡', 0) }
  assert.equal(label(choice), '0')
  assert.equal(label({ ...paid, future: true }), 'Algo Trading · Place 0₡')
  for (const invalid of [
    { ...paid, source: { hidden: true } },
    { ...paid, instruction: { key: 'Place {0}₡' } },
    { ...paid, answer: true },
    { kind: 'private', actor: 'runner', instruction: paid.instruction },
  ]) assert.throws(() => label(invalid))
})

test('row choices describe the operation even when the selected row never fires', () => {
  const source = { id: 'heimdall_1_0' }
  const label = (mode: string) => english(moveMessage(readPlaybackMove({
    kind: 'choice', actor: 'runner', source, mode, amount: 1,
  })))
  assert.equal(label('order'), 'Heimdall 1.0 · Order · #1')
  assert.equal(label('copy'), 'Heimdall 1.0 · Copy · #1')
  assert.equal(label('keep-paid'), 'Heimdall 1.0 · Break all except #1')
  const rowBreaker = { id: 'grappling_hook', uid: 'second' }
  const request = { kind: 'choice', actor: 'runner', mode: 'keep', amount: 1, source, rowBreaker }
  const before = { rig: [{ ...rowBreaker, uid: 'first' }, rowBreaker] } as import('../../types.ts').View
  assert.equal(english(moveMessage(readPlaybackMove(request), before)),
    'Trash #2 Grappling Hook · Heimdall 1.0 · Break all except #1')
  assert.throws(() => readPlaybackMove({ ...request, mode: 'keep-paid' }))
  assert.throws(() => readPlaybackMove({ ...request, rowBreaker: { hidden: true } }))
})

test('an amount owns the replay wording and a paid access keeps its additional costs', () => {
  const label = (wire: unknown) => english(moveMessage(readPlaybackMove(wire)))
  const reply = { kind: 'choice', actor: 'runner', source: { id: 'the_twinning' }, amount: 0 }
  const instruction = msg('Spend 2 · +2 accesses')
  assert.equal(label({ ...reply, instruction }), 'The Twinning · 0')
  assert.equal(label({ ...reply, reply: 'powerAccess' }), 'The Twinning · Decline')
  assert.throws(() => label({ ...reply, reply: 'powerAccess', instruction }))
  const trash = { kind: 'trash', actor: 'runner', card: { id: 'marilyn_campaign' }, credits: 3 }
  assert.equal(label(trash), 'Trash Marilyn Campaign · 3₡')
  const steal = { kind: 'steal', actor: 'runner', card: { id: 'napd_contract' }, credits: 4, clicks: 1 }
  assert.equal(label(steal), 'Steal NAPD Contract · 4₡ · 1 click')
  const cost = { kind: 'powerAndStealth', returned: 0 }
  assert.throws(() => label({ ...steal, accessCost: cost }))
  assert.throws(() => label({ ...trash, accessCost: cost }))
  const tool = label({ ...trash, source: { id: 'lampades' }, accessCost: cost })
  assert.match(tool, /Lampades.*3.*stealth.*1 power counter/i)
})

test('each contribution names exactly one real account, including the rest of a split', () => {
  const payment = { kind: 'pay', actor: 'runner', credits: 3 }
  const source = { id: 'penumbral_toolkit', uid: 'first' }
  const card = { account: 'card', credits: 2, source }
  const pool = { account: 'pool', credits: 1 }
  const run = { account: 'run', credits: 0 }
  const split = { ...payment, ...card, remaining: [pool, run] }
  const label = (wire: unknown) => english(moveMessage(readPlaybackMove(wire)))
  assert.equal(label(split), '2₡ from Penumbral Toolkit · 1₡ from Credit pool')
  assert.throws(() => label({ ...split, remaining: [{ ...pool, amount: 1 }] }))
  assert.equal(label({ ...split, remaining: [{ ...pool, future: 4 }, run] }), label(split))
  for (const wrong of [{ account: 'card', credits: 3 }, { ...pool, source }, { ...run, source }]) {
    assert.throws(() => label({ ...payment, ...wrong }))
    assert.throws(() => label({ ...split, remaining: [pool, wrong] }))
  }
})

test('a recording cannot combine incompatible access instructions, row choices or prices', () => {
  const source = { id: 'carnivore' }
  const target = { id: 'marilyn_campaign' }
  const ability = { kind: 'ability', actor: 'runner', source, target }
  const only = { ...ability, mode: 'discard-only', accessCost: { kind: 'discardOnly', count: 2 } }
  assert.match(english(moveMessage(readPlaybackMove(only))), /Trash 2 cards from your grip/)
  assert.deepEqual(readPlaybackMove({ ...only, accessCost: { ...only.accessCost, future: true } }), only)
  const reply = { kind: 'choice', actor: 'runner', source: { id: 'nyashia' }, amount: 1 }
  for (const wrong of [
    { ...only, accessCost: { ...only.accessCost, net: 1 } },
    { ...only, mode: 'host' }, { ...ability, mode: 'discard-only' }, { ...only, credits: 3 },
    { ...reply, reply: 'powerAccess', credits: 5 }, { ...reply, reply: 'freeAccess', answer: true },
    { ...reply, mode: 'order', answer: false }, { ...reply, mode: 'copy', amount: 0 },
    { ...reply, reply: 'deposit', purpose: 'access' }, { ...reply, server: 'hq' },
    { kind: 'trash', actor: 'runner', source, card: target, credits: 3,
      accessCost: { kind: 'grip', count: 2, returned: 0 } },
  ]) assert.throws(() => readPlaybackMove({ ...wrong, future: true }))
})

test('a counter boost renders its recorded gain, with +2 only as a fallback for older tapes', () => {
  const boost = { kind: 'counter-pump', actor: 'runner', counter: 'power' }
  const label = (wire: unknown) => english(moveMessage(readPlaybackMove(wire)))
  assert.equal(label(boost), 'Spend 1 power counter for +2 strength')
  assert.equal(label({ ...boost, strengthGain: 3 }), 'Spend 1 power counter for +3 strength')
  assert.throws(() => label({ ...boost, strengthGain: -1 }))
})

test('Old decisions recover the disclosed card without changing the caption or interpreting a literal argument', () => {
  const conduit = 'Add a virus counter to Conduit? Each counter adds 1 access when you use Conduit to run R&D.'
  const literal = 'Conduit $& {1}'
  const languages = translated.map(locale => pack(locale))
  for (const [key, name] of Object.entries({ ...cardCaptions, [conduit]: 'Conduit' })) {
    const old = key.includes('{credits}') ? named(key, { credits: literal }) : key.includes('{0}') ? msg(key, literal) : msg(key)
    const caption = english(old)
    const current = replayCaption(caption, old)
    assert.equal(english(current), caption)
    assert.equal(replayCaption(caption, current), current)
    for (const lang of languages) {
      const label = lang.translate(current)
      assert.deepEqual(lang.parts(old), lang.parts(current))
      assert.ok(current.key === '@card' || lang.hasKey(current.key), current.key)
      const title = lang.name(name)
      assert.ok(title && label.includes(title), lang.locale + ' · ' + label)
      if (old.args) assert.ok(label.includes(literal))
    }
  }
})

for (const locale of translated) {
  test(locale + ' renders recovered historical replay wording from translated keys', () => {
    const lang = pack(locale)
    for (const [id, mode, label] of [
      ['nightmare_archive', 'score', 'Add to score area · −1 point'],
      ['nightmare_archive', 'damage', 'Suffer 1 core damage'],
      ['business_as_usual', 'remove-virus-none', 'Remove virus counters (none on the board)'],
    ]) {
      const message = moveMessage({ kind: 'choice', actor: id === 'nightmare_archive' ? 'runner' : 'corp', source: { id }, mode })
      assert.ok(lang.translate(message).endsWith(' · ' + lang.catalog[label]), id + ' ' + mode)
    }
    const move = mappedReplayMessage(msg('@legacy', 'Mulligan'), 'caption')
    assert.ok(lang.hasKey('Mulligan'))
    assert.deepEqual(move, msg('Mulligan'))
    assert.equal(lang.translate(move), lang.t('Mulligan'))
    for (const raw of ['Mission complete', 'Puzzle solved']) {
      const message = mappedReplayMessage(msg('@legacy', raw), 'log')
      assert.ok(lang.hasKey(raw))
      assert.deepEqual(message, msg(raw))
      assert.equal(english(message), raw)
      const display = displayLog({ raw, kind: 'other', message }, lang)
      assert.equal(display.map(part => part.text).join(''), lang.t(raw))
    }
    const t = (key: string, values?: Record<string, string>) => {
      assert.ok(lang.hasKey(key), locale + ' missing ' + key)
      return lang.t(key, values)
    }
    const wins = t('{0} wins', { 0: t('Corp') })
    const scout = (server: string) => t('Scouted {server}', { server: t(server) })
    const price = mappedReplayMessage(msg('@legacy', '2 cr'), 'caption')
    assert.equal(english(price), '2 cr')
    assert.equal(lang.translate(price), '2₡')
    assert.equal(english(msg('gain 1 credits')), 'gain 1 credits')
    assert.equal(t('gain 1 credits'), t('gain {credits}', { credits: t('{n} credit', { n: '1' }) }))
    const earned = msg('earn {0} cr', '2')
    assert.equal(english(earned), 'earn 2 cr')
    assert.equal(lang.translate(earned), t('gain {credits}', { credits: '2₡' }))
    const virus = { key: 'Add a virus to {card}?', args: { card: cardAlias('Conduit') } }
    assert.equal(english(virus), 'Add a virus to Conduit?')
    const modern = t('Add a virus counter to {0}? Each counter adds {1} access when you use {2} to run R&D.',
      { 0: lang.name('Conduit')!, 1: '1', 2: lang.name('Conduit')! })
    assert.equal(lang.translate(virus), modern.match(/^.*?[?？]/u)?.[0])
    assert.equal(t('Threat {0}', { 0: '3' }), t('Threat 3 · {0}?', { 0: 'X' }).split(' · ')[0])
    for (const raw of ['Choose the effect', 'Choose the next card to access']) {
      const prompt = mappedReplayMessage(msg('@legacy', raw), 'caption')
      assert.equal(english(prompt), raw)
      assert.deepEqual(prompt, msg(raw))
      assert.equal(lang.translate(prompt), t(raw))
      assert.notEqual(lang.translate(prompt), raw)
    }
    const declined = 'Threat 3 · Remove virus counters (none on the board)? · No'
    const choice = mappedReplayMessage(legacyMessage(declined), 'caption')
    assert.equal(english(choice), declined)
    assert.equal(lang.translate(choice),
      t('Threat 3 · {0}?', { 0: t('Remove virus counters (none on the board)') }) + ' · ' + t('No'))
    const position = t('#{0}', { 0: '27' })
    assert.match(position, /27/)
    assert.notEqual(position, '#27')
    const operation = 'Trash which type? Icebreakers are safe. The Runner can pay 3₡ per card to save it.'
    assert.equal(t(operation), t('Game Over · ' + operation).split(' · ')[1])
    const cost = 'trash 2 cards from grip to trash this card'
    assert.equal(t(cost), t('Carnivore · ' + cost).split(' · ')[1])
    const amounts = { 0: '3', 1: '3' }
    assert.equal(t('Both · gain then draw'), t('Gain {0}₡, then draw {1} cards', amounts))
    assert.equal(t('Both · draw then gain'), t('Draw {0} cards, then gain {1}₡', amounts))
    assert.notEqual(t('Both · gain then draw'), t('Both · draw then gain'))
    const prana = 'Prevent 1 net damage for 3 credits and a power counter?'
    assert.match(t(prana), /3₡/)
    assert.notEqual(t(prana), prana)
    const breakers = mappedReplayMessage(msg('Break {0} · {1}₡', msg('@legacy', 'any number'), '3'), 'caption')
    assert.equal(english(breakers), 'Break any number · 3₡')
    assert.equal(lang.translate(breakers), t('Break any number') + ' · 3₡')
    for (const name of ['Express', 'Index', 'Perimeter', 'Switchboard', 'Voltage', 'Workbench']) {
      const card = mappedReplayMessage(msg('Steal {0}', msg('@legacy', name)), 'caption')
      assert.deepEqual(card, msg('Steal {0}', cardAlias(name)))
      assert.equal(lang.translate(card), t('Steal {0}', { 0: lang.name(name)! }))
    }
    for (const [raw, ...parts] of [
      ['Puzzle · Open Pit', t('Puzzle'), t('Open Pit')],
      ['corp wins · Mission complete', wins, t('Mission complete')],
      ['corp wins · Agenda points', wins, t('Agenda points')],
      ['Scouted HQ · Skunkworks', scout('HQ'), t('Skunkworks')],
      ['Scouted R&D · Main ice · barrier', scout('R&D'), t('Main ice'), t('barrier')],
      ['Mark · HQ', t('Mark'), t('HQ')],
    ]) {
      const recorded = legacyLog(raw)
      const message = mappedReplayMessage(recorded.message, 'log')
      assert.ok(!JSON.stringify(message).includes('"@legacy"'), raw)
      const display = displayLog({ ...recorded, message }, lang)
      assert.equal(display.map(part => part.text).join(''), parts.join(' · '))
    }
  })

  test(locale + ' keeps generated choices, public log links and recorded decisions consistent', () => {
    const lang = pack(locale)
    const { title } = lang
    const caption = (text: string) => lang.translate(legacyMessage(text))
    // A fallback in both the menu and replay must still fail the check.
    const t: typeof lang.t = (key, values) => {
      if (key.includes('{')) assert.ok(lang.catalog[key], key)
      return lang.t(key, values)
    }
    const liveAndReplay = (message: ChoiceMessage, expected: string) => {
      const choice = choiceLabel(message)
      assert.equal(lang.label(choice), expected, choice.label)
      assert.equal(caption(choice.label), expected, choice.label)
    }
    const receipt = (raw: string, expected: string) => {
      const original = parseLog(raw).parts
      const entry = legacyLog(raw)
      const parts = displayLog(entry, lang)
      assert.equal(parts.map(p => p.text).join(''), expected, raw)
      const links = (items: typeof original) => items.filter(p => p.kind !== 'text').map(p => p.id ?? p.kind).sort()
      assert.deepEqual(links(parts), links(original), raw)
      assert.equal(lang.translate(entry.message), expected, raw)
    }
    for (const type of iceKinds) {
      assert.ok(lang.catalog[type], type)
      const already = t('{0} · already present', { 0: t(type) })
      liveAndReplay({ kind: 'iceType', type, present: true }, already)
      liveAndReplay({ kind: 'iceType', type, present: false }, t(type))
      const gain = t('{card} gains {types} this encounter', { card: title({ id: 'tithe' }), types: t(type) })
      receipt(gainedTypes('Tithe', [type], true) + ' · Pelangi · 1 virus counter',
        [gain, title({ id: 'pelangi' }), t('{n} virus counter', { n: 1 })].join(' · '))
      const question = 'Which subtype should Tithe gain for this encounter?'
      assert.equal(lang.translate(legacyLog(question + ' · ' + type + ' · already present').message), caption(question) + ' · ' + already)
      const effect = 'This ice gains ' + type + ' for this encounter.'
      assert.equal(caption(effect), t('This ice gains {0} for this encounter.', { 0: t(type) }))
    }
    for (const types of primaryIceSets) {
      const words = types.map(type => t(type))
      liveAndReplay({ kind: 'iceTypes', types }, words.join(' + '))
      const prompt = 'Choose ice subtypes · ' + types.join(' + ')
      assert.equal(caption(prompt), t('Choose ice subtypes') + ' · ' + words.join(' + '))
      receipt(gainedTypes('Lycian Multi-Munition', types, false),
        t('{card} gains {types}', { card: title({ id: 'lycian_multi_munition' }), types: words.join(', ') }))
    }
    for (const type of trashTypes) {
      liveAndReplay({ kind: 'noTarget', type }, t('Trash 1 installed {0} · No target', { 0: t(type) }))
    }
    for (const change of stealthChanges) {
      const sign = (change < 0 ? '−' : '+') + Math.abs(change)
      const expected = t('Spend {credits} for {change} strength', { credits: t('{n} stealth credit', { n: 1 }), change: sign })
      liveAndReplay({ kind: 'stealth', change }, expected)
      receipt('Spend 1 stealth credit for ' + sign + ' strength', expected)
    }
    for (const type of pumpCounters) {
      const expected = t('Spend {credits} for {change} strength', { credits: t('{n} ' + type + ' counter', { n: 1 }), change: '+2' })
      liveAndReplay({ kind: 'counterPump', type }, expected)
      receipt('Spend 1 ' + type + ' counter for +2 strength', expected)
    }
    // Mu Safecracker charges 1 stealth credit for HQ and 2 for R&D.
    for (const cost of ['1 stealth credit', '2 stealth credits']) {
      const raw = 'Pay ' + cost + ' for an extra access?'
      const expected = t('Pay {0} for an extra access?', { 0: caption(cost) })
      assert.equal(caption(raw), expected)
    }
    for (const cost of prices) {
      const credits = t(cost === 1 ? '{n} stealth credit' : '{n} stealth credits', { n: cost })
      const expected = t('Trash with {card}', { card: title({ id: 'lampades' }) }) + ' · ' +
        t('{counter} and {credits}', { counter: t('{n} power counter', { n: 1 }), credits })
      const { label, labelMessage, pickVerb, pickVerbMessage } = lampadesTrash(cost)
      const compact = t('Trash · 1 power + {0}₡ stealth', { 0: cost })
      for (const [raw, message, translated] of [[label, labelMessage, expected], [pickVerb, pickVerbMessage, compact]] as const) {
        assert.equal(lang.translate(message), translated)
        assert.equal(caption(raw), translated)
      }
      receipt('Trash with Lampades · 1 power counter and ' + cost + (cost === 1 ? ' stealth credit' : ' stealth credits'), expected)
    }
    for (const position of ['top', 'bottom']) {
      const hint = '{0} is on the ' + position + ' of R&D.'
      assert.equal(caption(hint.replace('{0}', 'Tithe')), t(hint, { 0: title({ id: 'tithe' }) }))
    }
    for (const c of corp) {
      const card = c.title
      liveAndReplay({ kind: 'placement', bottom: false, card }, t('Top · above {0}', { 0: title(c) }))
      liveAndReplay({ kind: 'placement', bottom: true, card }, t('Bottom · below {0}', { 0: title(c) }))
    }
    for (let mask = 1; mask < 1 << breakerPairs.length; mask++) {
      const roles = breakerPairs.filter((_, bit) => mask & (1 << bit))
      const lost = roles.map(r => ({ type: r.type, ice: r.plural }))
      const required = roles.map(r => r.breaker)
      assert.equal(breakerAdvice(lost, lang), roles.length === 1
        ? t('Keep a {0} for {1}. None left to draw.', { 0: t(roles[0].type), 1: t(roles[0].plural) })
        : t('No more {0} to draw.', { 0: lang.list(roles.map(r => t(r.type + 's')), 'disjunction') }))
      const names = required.map(id => title({ id }))
      assert.equal(lessonAdvice(required, required, lang), names.length === 1
        ? t('Keep one {card}. Unmark a copy.', { card: names[0] })
        : t('Keep one copy of each of these cards: {cards}.', { cards: lang.list(names) }))
    }
  })
}

test('a live choice localizes only its template and explicitly marked cards, even after serialization', () => {
  const key = 'Choose {0} for {1}'
  const literal = 'Draw · $& {0}'
  const move = labeled(msg(key, cardAlias('Tithe'), literal))
  const languagePack = language('zh-Hant', {
    [key]: '為{1}選擇{0}',
    [move.label]: 'Wrong lookup',
    [literal]: 'Wrong substitution',
  })
  const recorded = JSON.parse(JSON.stringify(move))
  assert.equal(languagePack.label(recorded), '為' + literal + '選擇' + languagePack.title({ id: 'tithe' }))
  assert.equal(english(recorded.labelMessage), move.label)
  // An interrupted catalog update must not discard or duplicate a cost.
  const damaged = language('zh-Hant', { [key]: '選擇{0}或{0}' })
  assert.equal(damaged.label(move), 'Choose ' + damaged.title({ id: 'tithe' }) + ' for ' + literal)
})
