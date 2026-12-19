import assert from 'node:assert/strict'
import { readFileSync } from 'node:fs'
import test from 'node:test'
import { cards } from '../../catalog.ts'
import { runnerIds, runnerKitFor } from '../../heist/kits.ts'
import { systems } from '../../heist/systems.ts'
import { identityName } from '../../ui/cards/names.ts'
import { translated } from '../../ui/i18n/messages.ts'
import { language } from '../../ui/i18n/translator.ts'
import { pack } from '../ui/languagePack.ts'

// The four forms of a system share a title. Deck cards and other systems
// must remain distinguishable in advice, log links and card previews.
test('Heist system names are distinct from printed cards, Runner kits and each other in every language', () => {
  const key = (s: string) => s.normalize('NFKC').toLowerCase().replace(/[^\p{L}\p{M}\p{N}]/gu, '')
  const source = new URL('../../../library/raw/netrunnerdb-cards.json', import.meta.url)
  const { data }: { data: { title: string }[] } = JSON.parse(readFileSync(source, 'utf8'))
  const printed = new Map(data.map(({ title }) => [key(title), title]))
  for (const locale of ['en', ...translated] as const) {
    const lang = locale === 'en' ? language(locale) : pack(locale)
    const names = new Map(printed)
    for (const id of runnerIds) {
      const { name } = runnerKitFor(id)
      names.set(key(lang.t(name)), name)
    }
    for (const card of Object.values(cards)) {
      const local = lang.card(card)
      const titles: string[] = [local.title, ...local.faces.map(face => face.title)]
      if (local.alias) titles.push(local.alias)
      if (card.type === 'identity') titles.push(identityName(local.title, card.title))
      for (const title of titles) names.set(key(title), card.title)
    }
    for (const { name } of Object.values(systems)) {
      const title = lang.t(name)
      const conflict = names.get(key(title))
      assert.equal(conflict, undefined, `${locale} · ${name} (${title}) conflicts with ${conflict}`)
      names.set(key(title), name)
    }
  }
})
