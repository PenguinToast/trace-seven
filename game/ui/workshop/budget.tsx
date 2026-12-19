import { formatLabel } from '../formatLabel.ts'
import { useLanguage } from '../i18n/language.tsx'
import { useState } from 'react'
import { deckStats, freeProgramCopy, fixedList, formatRestrictions, type Deck } from '../../catalog.ts'
import { Glyph } from '../icons.tsx'
import { DeckRule } from '../formatRules.tsx'
import type { Message } from '../../engine/messages.ts'
import { Modal } from '../shared.tsx'
import { LessonText } from '../table/LessonText.tsx'

export function Budget({ deck, errors }: { deck: Deck; errors: Message[] }) {
  const { t, quantity } = useLanguage()
  const [open, show] = useState(false)
  const { size, influence, limit, points, minimum, required, listPoints, pointLimit, restricted } = deckStats(deck)
  const fixed = fixedList(deck.format)
  const corp = deck.side === 'corp'
  const label = t(errors.length ? 'Deck needs edits' : 'Deck is legal')
  return <>
    <button className="bare ws-budget" aria-haspopup="dialog" aria-label={label} onClick={() => show(true)}>
      <span data-over={!fixed && size < minimum}>{t('Cards')}<b>{size}{!fixed && ' / ' + minimum + '+'}</b></span>
      {!fixed && <span data-over={limit != null && influence > limit}>{t('Influence')}<b>{influence} / {limit ?? '∞'}</b></span>}
      {corp && <span data-over={!fixed && (points < required || points > required + 1)}>{t('Points')}
        <b>{points}{!fixed && ' / ' + required + '–' + (required + 1)}</b>
      </span>}
      {pointLimit != null && <span data-over={listPoints! > pointLimit}>
        {t('Eternal points')}<b>{listPoints} / {pointLimit}</b>
      </span>}
      {restricted && <span data-over={restricted.length > 1}>
        {t('Restricted')}<b>{restricted.length} / 1</b>
      </span>}
      <span className="ws-status" data-over={!!errors.length}>
        <Glyph name={errors.length ? 'badPub' : 'check'} />
        {errors.length ? quantity(errors.length, 'issue') : t('Legal')}
        <Glyph name="chevron" />
      </span>
    </button>
    {open && <Modal close={() => show(false)} label={label}>
      <h2>{label}</h2>
      {errors.length ? <>
        <p>{t('Save this deck as a draft anytime. To play it in {format}, fix the following.', { format: formatLabel(deck.format, t) })}</p>
        <ul className="issues">{errors.map((e, i) => <li key={i}><DeckRule rule={e} /></li>)}</ul>
      </> : <p>{t('This deck is ready to play in {format}.', { format: formatLabel(deck.format, t) })}</p>}
      {fixed ? <p>{t('Both decks are preset. Choose a constructed format to edit the cards.')}</p> : <>
        <p>{limit === null
          ? <LessonText values={{ minimum }}>{'Your identity requires at least {minimum} cards and has unlimited influence.'}</LessonText>
          : <LessonText values={{ minimum, limit }}>{'Your identity requires at least {minimum} cards and allows {limit} influence.'}</LessonText>}
          {' '}{t('Each colored dot beside an out-of-faction card costs one influence per copy.')}
          {freeProgramCopy(deck.identity) && <> {t('First copy of each program costs no influence')}.</>}</p>
        {formatRestrictions(deck.format).map(rule => <p key={rule.key}><DeckRule rule={rule} /></p>)}
        {corp && <p><LessonText values={{
          size: Math.max(size, minimum), min: required, max: required + 1,
        }}>{'A deck of {size} cards needs {min} or {max} agenda points.'}</LessonText>
          {' '}{t('The requirement rises by two points every five cards.')}</p>}
      </>}
    </Modal>}
  </>
}
