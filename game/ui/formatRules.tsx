import { catalogKey } from './i18n/messages.ts'
import { display } from './i18n/slots.ts'
import { useLanguage } from './i18n/language.tsx'
import { useId, useState } from 'react'
import { createPortal } from 'react-dom'
import { banLists, cardLegality, cards, fixedList, formats, type Card } from '../catalog.ts'
import { english, joinMessages, msg, type Message } from '../engine/messages.ts'
import { sides } from '../protocol.ts'
import { Glyph } from './icons.tsx'
import { Details, dismissMenu, Modal } from './shared.tsx'
import { LessonContent, LessonText } from './table/LessonText.tsx'
import { Readout } from './table/Readout.tsx'
import './formats.css'

export const defaultFormat = 'standard'
export const points = (format: string) => format === 'starter' ? '6 agenda points' : '7 agenda points'

// Pools match the shipped catalog. Ban counts and restrictions come from
// the same balance updates that the deck validator uses.
const summaries: Record<string, string> = {
  standard: 'Broad tournament pool with the Standard ban list.',
  startup: 'Smaller tournament pool. System Gateway, Elevation and Vantage Point, with Startup bans and an agenda limit.',
  core: 'Build with System Gateway and Elevation. No bans.',
  system_gateway: 'Build with System Gateway alone. No bans.',
  open: 'Open NSG cards without tournament bans.',
  unlimited: 'All cards for constructed play in this game. No bans. Normal deckbuilding limits apply.',
  starter: 'Learn with two short, preset System Gateway decks. The first to 6 agenda points wins.',
  boosted: 'Add the System Gateway boosters to the First game decks. Both decks are preset. Play to 7 agenda points.',
}

const boxes = ['system_gateway', 'core']
const teaching = Object.keys(summaries).filter(fixedList)

function rules(format: string) {
  const pool = format === 'standard'
    ? 'The main tournament format. Includes the Startup sets plus Ashes, Borealis and Liberation.'
    : format === 'startup'
    ? 'The smaller tournament pool includes System Gateway, Elevation and Vantage Point.'
    : summaries[format]
  return joinMessages([msg(catalogKey(pool)), ...(banLists[format]?.restrictions ?? [])], ' ')
}

export function DeckRule({ rule }: { rule: Message }) {
  const { translate } = useLanguage()
  return <LessonContent source={english(rule)}>{translate(rule)}</LessonContent>
}

type FormatChoice = {
  format: string
  onChange?: (format: string) => void
  includeFixed?: boolean
  original?: string
  describe?: boolean
}

export function FormatPicker({ format, original, includeFixed, onChange, describe }: FormatChoice) {
  const { t, translate } = useLanguage()
  const id = useId()
  const presets = teaching.filter(k => includeFixed || k === format || k === original)
  const [open, show] = useState(false)
  const list = banLists[format]
  const label = t(formats[format])

  function choice(id: string, grouped = false) {
    return <section key={id} data-current={id === format || undefined}>
      <h3>{t(formats[id])}</h3>
      {id === format ? <small><Glyph name="check" /> {t('Current')}</small> :
        onChange && <button aria-label={t('Use') + ' ' + t(formats[id])} onClick={e =>
          dismissMenu(e.currentTarget, () => { onChange(id); show(false) })
        }>{t('Use')}</button>}
      {!grouped && <p><DeckRule rule={rules(id)} /></p>}
      <FormatRules format={id} />
    </section>
  }
  return <>
    {describe ? <button type="button" className="formatPicker" aria-haspopup="dialog"
      aria-label={t('Change format') + ' · ' + label} aria-describedby={id}
      onClick={e => { e.currentTarget.focus({ preventScroll: true }); show(true) }}>
      <span><small>{t('Format')}</small> <strong>{label}</strong>
        <span className="formatSummary" id={id}>{t(catalogKey(summaries[format]))}</span>
      </span>
      <Glyph name="chevron" />
    </button> : <Readout className={onChange ? 'formatPicker' : 'bare formatLabel'}
      label={label + ' · ' + t(points(format))}
      aria-label={onChange ? t('Change format') + ' · ' + label : label + ' · ' + t('Compare formats')}
      help={<>{translate(rules(format))} {list && t('{n} cards banned.', { n: list.banned.length })}
        <span className="formatHint">{t('Select to compare formats.')}</span></>}
      open={() => show(true)}>
      {onChange ? <><span>{label}</span><Glyph name="chevron" /></> : <>{label}<Glyph name="info" /></>}
    </Readout>}
    {open && createPortal(
      <Modal label={t('Game formats')} close={() => show(false)}>
        <div className="formatGuide">
          <h2>{t('Game formats')}</h2>
          <p><LessonText>{presets.includes('starter')
            ? 'Play to 7 agenda points, or 6 in First game.' : 'Play to 7 agenda points.'}</LessonText></p>
          {choice('standard')}
          {choice('startup')}
          {choice('open')}
          {choice('unlimited')}
          <details open={boxes.includes(format)}>
            <summary>{t('Boxed sets')}</summary>
            <p>{t('Build with System Gateway alone or add Elevation. No bans.')}</p>
            {boxes.map(id => choice(id, true))}
          </details>
          {presets.length > 0 && <details open={fixedList(format)}>
            <summary>{t('Preset decks')}</summary>
            {presets.map(id => choice(id))}
          </details>}
        </div>
      </Modal>, document.body)}
  </>
}

export function FormatLabel({ format }: { format: string }) {
  return <FormatPicker format={format} includeFixed />
}

export function LegalityBadge({ card, format }: { card: Card; format: string }) {
  const { t } = useLanguage()
  if (fixedList(format)) return null
  const status = cardLegality(card, format)
  if (status === 'legal') return null
  return (
    <small className={'legality ' + status}>
      {t(status === 'banned' ? 'Banned in {format}' : 'Outside {format}', { format: t(formats[format]) })}
    </small>
  )
}

export function FormatRules({ format }: { format: string }) {
  const { card: localize, t, translate, locale } = useLanguage()
  const list = banLists[format]
  const [open, setOpen] = useState(false)
  const [detail, pick] = useState('')
  if (!list) return null
  const view = t('View {n} banned cards', { n: list.banned.length })
  const name = translate(list.heading)
  const effective = locale === 'en' ? list.effective
    : new Date(list.effective).toLocaleDateString(locale, { dateStyle: 'medium', timeZone: 'UTC' })
  return (
    <>
      <button className="bare deck-inspect" aria-haspopup="dialog" onClick={() => setOpen(true)}
        aria-label={view + ' · ' + t(formats[format])}>
        {view} <Glyph name="chevron" />
      </button>
      {open && (
        <Modal label={name} close={() => setOpen(false)} wide>
          <div className="ban-list">
            <small>{t('Effective {date}', { date: display(effective) })}</small>
            <h2>{name}</h2>
            {list.restrictions.map((rule) => (
              <p key={rule.key}><DeckRule rule={rule} /></p>
            ))}
            <p>
              <LessonText values={{ format: t(formats[format]) }}>{'These cards and identities are banned in {format}.'}</LessonText>{' '}
              <a href={list.source} target="_blank" rel="noreferrer">
                {t('Read the NSG update')} <Glyph name="launch" />
              </a>
            </p>
            <div className="ban-sides">
              {sides.map((side) => {
                const banned = list.banned.map((k) => cards[k]).filter((card) => card.side === side)
                return (
                  <div key={side} className={side}>
                    <small>
                      {t(side === 'corp' ? 'Corp' : 'Runner')} · {banned.length}
                    </small>
                    {banned.map((card) => (
                      <button key={card.id} data-preview={card.art} onClick={() => pick(card.id)}>
                        {localize(card).title}
                      </button>
                    ))}
                  </div>
                )
              })}
            </div>
          </div>
          {detail && (
            <Modal close={() => pick('')} label={localize(cards[detail]).title} wide>
              <Details card={cards[detail]}>
                <LegalityBadge card={cards[detail]} format={format} />
              </Details>
            </Modal>
          )}
        </Modal>
      )}
    </>
  )
}
