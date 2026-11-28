import { useId, useState } from 'react'
import { createPortal } from 'react-dom'
import { banLists, cardLegality, cards, fixedList, formats, type Card } from '../catalog.ts'
import { sides } from '../protocol.ts'
import { Glyph } from './icons.tsx'
import { Details, Modal } from './shared.tsx'
import { Readout } from './table/Readout.tsx'
import './formats.css'

export const defaultFormat = 'standard'
export const points = (format: string) => format === 'starter' ? '6 agenda points' : '7 agenda points'

// Pools match the shipped catalog. Ban counts and restrictions come from
// the same balance updates that the deck validator uses.
const summaries: Record<string, string> = {
  standard: 'The main tournament format. A broad card pool with the Standard ban list.',
  startup: 'Smaller tournament pool. System Gateway, Elevation and Vantage Point, with Startup bans and an agenda limit.',
  core: 'Build with System Gateway and Elevation. No bans.',
  system_gateway: 'Build with System Gateway alone. No bans.',
  open: 'All cards for constructed play in this game. No bans. Normal deckbuilding limits apply.',
  starter: 'Learn with two short, preset System Gateway decks. The first to 6 agenda points wins.',
  boosted: 'Add the System Gateway boosters to the First game decks. Both decks are preset. Play to 7 agenda points.',
}

const boxes = ['system_gateway', 'core']
const teaching = Object.keys(summaries).filter(fixedList)
const boxLabel = 'Boxed sets'
const boxGuide = 'Build with System Gateway alone or add Elevation. No bans.'

function rules(format: string) {
  const pool = format === 'standard'
    ? 'The main tournament format. Includes the Startup sets plus Ashes, Borealis and Liberation.'
    : format === 'startup'
    ? 'The smaller tournament pool includes System Gateway, Elevation and Vantage Point.'
    : summaries[format]
  return [pool, ...(banLists[format]?.restrictions ?? [])].join(' ')
}

type FormatChoice = {
  format: string
  onChange: (format: string) => void
  includeFixed?: boolean
  original?: string
  describe?: boolean
}

function FormatHelp({ format, presets = teaching, onChange, picker }: {
  picker?: boolean
  format: string
  presets?: string[]
  onChange?: FormatChoice['onChange']
}) {
  const [open, show] = useState(false)
  const list = banLists[format]
  const label = formats[format]

  function choice(id: string, grouped = false) {
    return <section key={id} data-current={id === format || undefined}>
      <h3>{formats[id]}</h3>
      {id === format ? <small><Glyph name="check" /> Current</small> :
        onChange && <button aria-label={'Use ' + formats[id]} onClick={() => {
          onChange(id)
          show(false)
        }}>Use</button>}
      {!grouped && <p>{rules(id)}</p>}
      <FormatRules format={id} />
    </section>
  }
  return <>
    <Readout className={picker ? 'formatPicker' : onChange ? 'formatInfo' : 'bare formatLabel'}
      label={label + ' · ' + points(format)}
      aria-label={picker ? 'Change format · ' + label : label + ' · Compare formats'}
      help={<>{rules(format)} {list && `${list.banned.length} cards banned.`}
        <span className="formatHint">Select to compare formats.</span></>}
      open={() => show(true)}>
      {picker ? <><span>{label}</span><Glyph name="chevron" /></> : <>{!onChange && label}<Glyph name="info" /></>}
    </Readout>
    {open && createPortal(
      <Modal label="Game formats" close={() => show(false)}>
        <div className="formatGuide">
          <h2>Game formats</h2>
          <p>The format determines which cards you can use. Play to 7 agenda points{presets.includes('starter') && ', or 6 in First game'}.</p>
          {choice('standard')}
          {choice('startup')}
          {choice('open')}
          <details open={boxes.includes(format)}>
            <summary>{boxLabel}</summary>
            <p>{boxGuide}</p>
            {boxes.map(id => choice(id, true))}
          </details>
          {presets.length > 0 && <details open={fixedList(format)}>
            <summary>Preset decks</summary>
            {presets.map(id => choice(id))}
          </details>}
        </div>
      </Modal>, document.body)}
  </>
}

export function FormatLabel({ format }: { format: string }) {
  return <FormatHelp format={format} />
}

// In the workshop, show the rules of each pool before asking the player to choose.
export function WorkshopFormat({ format, original, onChange }: FormatChoice) {
  return <FormatHelp picker format={format} onChange={onChange}
    presets={teaching.filter(k => k === format || k === original)} />
}

export function FormatSelect({ format, onChange, includeFixed, original, describe }: FormatChoice) {
  const id = useId()
  const presets = teaching.filter(k => includeFixed || k === format || k === original)
  const boxed = boxes.includes(format)
  const option = (k: string) => <option key={k} value={k}>{formats[k]}</option>
  return (
    <div className="formatSelect">
      {describe && <label htmlFor={id}>Format</label>}
      <div className="formatSelectRow">
        <select id={id} aria-label="Format" aria-describedby={describe ? id + '-help' : undefined}
          value={boxed ? 'core' : format} onChange={e => onChange(e.target.value)}>
          <optgroup label="Tournament">
            {option('standard')}
            {option('startup')}
          </optgroup>
          <optgroup label="No bans">
            {option('open')}
            <option value="core">{boxLabel}</option>
          </optgroup>
          {presets.length > 0 && <optgroup label="Preset decks">{presets.map(option)}</optgroup>}
        </select>
        <FormatHelp format={format} presets={presets} onChange={onChange} />
      </div>
      {boxed && <select aria-label="Included sets" value={format} onChange={e => onChange(e.target.value)}>
        {boxes.map(option)}
      </select>}
      {describe && <span id={id + '-help'}>{boxed ? boxGuide : summaries[format]}</span>}
    </div>
  )
}

export function LegalityBadge({ card, format }: { card: Card; format: string }) {
  if (fixedList(format)) return null
  const status = cardLegality(card, format)
  if (status === 'legal') return null
  return (
    <small className={'legality ' + status}>
      {status === 'banned' ? 'Banned in ' : 'Outside '}
      {formats[format]}
    </small>
  )
}

export function FormatRules({ format }: { format: string }) {
  const list = banLists[format]
  const [open, setOpen] = useState(false)
  const [detail, pick] = useState('')
  if (!list) return null
  return (
    <>
      <button className="bare deck-inspect" aria-haspopup="dialog" onClick={() => setOpen(true)}
        aria-label={`View ${list.banned.length} banned cards in ${formats[format]}`}>
        View {list.banned.length} banned cards <Glyph name="chevron" />
      </button>
      {open && (
        <Modal label={list.name} close={() => setOpen(false)} wide>
          <div className="ban-list">
            <small>Effective {list.effective}</small>
            <h2>{list.name}</h2>
            {list.restrictions.map((rule) => (
              <p key={rule}>{rule}</p>
            ))}
            <p>
              These cards and identities are banned in {formats[format]}.{' '}
              <a href={list.source} target="_blank" rel="noreferrer">
                Read the NSG update <Glyph name="launch" />
              </a>
            </p>
            <div className="ban-sides">
              {sides.map((side) => {
                const banned = list.banned.map((k) => cards[k]).filter((card) => card.side === side)
                return (
                  <div key={side} className={side}>
                    <small>
                      {side} · {banned.length}
                    </small>
                    {banned.map((card) => (
                      <button key={card.id} data-preview={card.art} onClick={() => pick(card.id)}>
                        {card.title}
                      </button>
                    ))}
                  </div>
                )
              })}
            </div>
          </div>
          {detail && (
            <Modal close={() => pick('')} wide>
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
