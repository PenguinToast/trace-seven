import { DeckArtwork } from '../cards/artwork.ts'
import { visibleLimit } from '../disabled.ts'
import { useLanguage } from '../i18n/language.tsx'
import { useCallback, useMemo, useState } from 'react'
import { cardLegality, cards, fixedList, type Card, type Deck } from '../../catalog.ts'
import { sparring } from '../../lists.ts'
import { sides } from '../../protocol.ts'
import type { DeckSeat } from '../deckDraft.ts'
import type { Side } from '../../types.ts'
import { FormatPicker, LegalityBadge, SeatEdition } from '../formatRules.tsx'
import { chosenFormat, type RuleChoice } from '../../ruleChoice.ts'
import { useRuleChoices } from '../useRuleChoices.ts'
import { Glyph, Icon } from '../icons.tsx'
import { sideName } from '../playerName.ts'
import { cardLabel, identityName } from '../cards/names.ts'
import { Details, Modal } from '../shared.tsx'
import { IdentityGallery, legalIdentities } from './IdentityGallery.tsx'
import { ChoiceGroup } from '../ChoiceGroup.tsx'
import './setup.css'

function firstIdentity(side: Side, format: string) {
  const preferred = sparring[side === 'runner' ? 'spar-anarch' : 'spar-hb'].identity
  const legal = legalIdentities(side, format)
  return legal.find(c => c.id === preferred) ?? legal[0]
}

export function DeckSetup({ deck, initialName, room, apply, close }: {
  deck?: Deck
  initialName?: string
  room?: DeckSeat
  apply: (deck: Deck, choice: RuleChoice) => void
  close: () => void
}) {
  const [name, setName] = useState(initialName ?? '')
  const [side, choose] = useState<Side>(deck?.side ?? room?.side ?? 'runner')
  const { deckChoice } = useRuleChoices()
  const [choice, setChoice] = useState<RuleChoice>(() => room ? { exact: room.format } : deck ? { exact: deck.format } : deckChoice)
  const format = chosenFormat(choice)
  const { title: cardTitle, t } = useLanguage(format)
  const [card, pick] = useState(() => (deck && cards[deck.identity]) ?? firstIdentity(side, format))
  const [chosen, markChosen] = useState(!!deck)
  const chooseIdentity = useCallback((card: Card) => { markChosen(true); pick(card) }, [])
  const [detail, inspect] = useState(false)
  const title = t(deck ? 'Edit deck' : 'New deck')
  const identityTitle = cardLabel(cardTitle(card))
  const fixed = fixedList(format)
  const legal = useMemo(() => legalIdentities(side, format), [side, format])
  const invalid = !legal.includes(card)
  const deckName = deck && name === initialName ? deck.name : name.trim() || identityName(identityTitle, card)
  const unchanged = deck?.name === deckName && deck.identity === card.id && deck.format === format

  function changeFormat(choice: RuleChoice) {
    setChoice(choice)
    const next = chosenFormat(choice)
    // Only the suggested identity can change automatically.
    if (fixedList(next) || (!chosen && cardLegality(card, next) !== 'legal')) pick(firstIdentity(side, next))
  }
  function submit() {
    if (!unchanged) apply({ ...deck, side, format, identity: card.id, name: deckName, cards: deck?.cards ?? {} }, choice)
  }

  return (
    <DeckArtwork format={format}><Modal label={title} close={close}>
      <div className={'deckSetup ' + side} data-fixed={fixed || undefined}>
        <header>
          <h2>{title}</h2>
          {!deck && !room && <ChoiceGroup value={side} className="segments" role="group" aria-label={t('Deck side')}>
            {sides.map(s =>
              <button key={s} className={s} aria-pressed={side === s} onClick={() => {
                if (s === side) return
                markChosen(false)
                choose(s)
                pick(firstIdentity(s, format))
              }}><Icon name={s} />{t(sideName(s))}</button>)}
          </ChoiceGroup>}
        </header>
        {room ? <div className="formatFields"><SeatEdition seat={room} /></div> :
          <FormatPicker choice={choice} onChange={changeFormat} original={deck?.format} />}
        <IdentityGallery key={side + format} legal={legal} format={format} card={card} pick={chooseIdentity} />
        <footer>
          <div className="identityChosen" aria-live="polite">
            <button className="bare" data-preview={card.art} aria-label={t('Inspect selected identity') + ' · ' + identityTitle}
              aria-haspopup="dialog" onClick={() => inspect(true)}>
              <Glyph name={invalid ? 'info' : 'check'} /><strong>{identityName(identityTitle, card)}</strong>
            </button>
            {invalid && <span className="identityIssue"><LegalityBadge card={card} format={format} /> {t('Replace to play.')}</span>}
          </div>
          <input aria-label={t('Name')} value={name} maxLength={120} placeholder={t('Deck name')} aria-description={t('Optional. Defaults to the identity name.')}
            onChange={e => setName(e.target.value)} onKeyDown={e => {
              if (e.key === 'Enter' && !e.nativeEvent.isComposing) {
                e.preventDefault()
                submit()
              }
            }} />
          <button className="primary" disabled={visibleLimit(unchanged, 'unchanged')} onClick={submit}>
            {t(deck ? 'Apply changes' : 'Start building')} <Glyph name={deck ? 'check' : 'arrow'} />
          </button>
        </footer>
      </div>
      {detail && <Modal close={() => inspect(false)} label={identityTitle} wide>
        <Details card={card}><LegalityBadge card={card} format={format} /></Details>
      </Modal>}
    </Modal></DeckArtwork>
  )
}
