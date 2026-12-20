// Checked by tsc. Widening a card slot to string (or branding arbitrary
// text in the resolver) makes the corresponding expectation fail.
import type { Card } from '../../catalog.ts'
import type { Face } from '../../types.ts'
import type { Language } from '../../ui/i18n/translator.ts'
import type { Translate } from '../../ui/i18n/messages.ts'
import type { MessagePart } from '../../ui/i18n/log.ts'
import type { CardPrint } from '../../ui/cards/CardPrint.tsx'
import type { ChoiceTile } from '../../ui/cards/ChoiceTile.tsx'
import type { AbilityButton } from '../../ui/table/AbilityButton.tsx'
import type { LocalizeCard } from '../../ui/workshop/search.ts'
import { canonicalSpelling, cardLabel, compactName, identityName } from '../../ui/cards/names.ts'
import { display } from '../../ui/i18n/slots.ts'

export function cardSlots(language: Language, card: Card, face: Face, helper: () => string) {
  const title = language.title(face)
  cardLabel(language.title({ id: card.id, face: 1 }))
  cardLabel(language.card(card).title)
  cardLabel(identityName(title, card))
  cardLabel(compactName(face, title))
  // @ts-expect-error A plain string has lost its source.
  cardLabel(helper())
  // @ts-expect-error Formatting prose cannot certify a card name.
  cardLabel(display(helper()))
  // @ts-expect-error Printed spellings may be ambiguous.
  identityName(language.printedTitle(card))
  // @ts-expect-error A search or export key cannot become a visible label.
  cardLabel(canonicalSpelling(card))
  // @ts-expect-error Named translation slots require resolved titles too.
  language.t('Choose {card}', { card: display(helper()) })
  const translate: Translate = language.t
  // @ts-expect-error Passing a translator to a helper keeps the card slot typed.
  translate('Choose {card}', { card: helper() })
  // @ts-expect-error Rich sentences have the same card slot contract.
  language.inline('Choose {card}', { card: helper() })
  // @ts-expect-error A string alone is not a public reference.
  language.title({ title: helper() })
  // @ts-expect-error Only seat projections can carry a title override.
  language.title({ id: card.id, title: helper() })
  // @ts-expect-error Action buttons cannot take custom strings as names.
  helper() satisfies Parameters<typeof AbilityButton>[0]['name']
  // @ts-expect-error A trigger or funding caption needs a structured message.
  display(helper()) satisfies Parameters<typeof AbilityButton>[0]['context']
  // @ts-expect-error Choice labels cannot use a raw catalog title.
  card.title satisfies Parameters<typeof ChoiceTile>[0]['title']
  // @ts-expect-error Accessible titles follow the same rule.
  helper() satisfies Parameters<typeof CardPrint>[0]['alt']
  // @ts-expect-error The log keeps the resolved title alongside its reference.
  ;({ kind: 'card', id: card.id, text: helper() } satisfies MessagePart)
  // @ts-expect-error A workshop localizer cannot return raw catalog records.
  ;((c: Card) => c) satisfies LocalizeCard
}
