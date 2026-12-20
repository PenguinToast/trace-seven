import { cardLabel } from './names.ts'
import type { Printings, PrintingEdits } from '../../poolPrintings.ts'
import { createContext, memo, useContext, useId, useMemo, useRef, useState } from 'react'
import { createPortal } from 'react-dom'
import { setNames, workshopCards, type Card } from '../../catalog.ts'
import captions from '../../data/copyCaptions.json' with { type: 'json' }
import { Glyph } from '../icons.tsx'
import { useLanguage } from '../i18n/language.tsx'
import { catalogKey, type Locale, type Translate } from '../i18n/messages.ts'
import { SettingsHelp } from '../SettingsHelp.tsx'
import { Modal } from '../shared.tsx'
import { searchTitles } from '../workshop/search.ts'
import { IdentityImage } from './IdentityRules.tsx'
import { CardPrint } from './CardPrint.tsx'
import { useArtFormat, usePrintSelection } from './artwork.ts'
import { prettify } from './labels.ts'
import { cardPrintings, defaultCardPrint, selectedPrint, printArt, type CardPrinting } from './printings.ts'
import { printedArtist } from './cardArt.ts'
import './printPicker.css'

type Choices = { printings: Printings; setPrintings: (changes: PrintingEdits) => void }
export const PrintChoices = createContext<Choices | undefined>(undefined)
export const printHelp = 'Pick a printing for all formats or follow the card pool. Anyone who sees your card sees that printing, even in replays. It’s fixed for the match when you mark yourself ready or start a solo game.'

// Reissues of the same image share a tile. Keep all their product names and
// keep the exact code when the saved choice or pool belongs to that tile.
const groups = new Map<string, CardPrinting[][]>()
const variants = new Map<string, number>()
const copyCaptions: Partial<Record<string, Record<Locale, string>>> = captions
for (const [id, prints] of Object.entries(cardPrintings)) {
  const images = new Map<string, CardPrinting[]>()
  const sets = new Map<string, Set<string>>()
  for (const p of prints!) {
    const key = p.imageCode
    const group = images.get(key)
    if (group) group.push(p)
    else images.set(key, [p])
    if (!sets.has(p.set)) sets.set(p.set, new Set())
    sets.get(p.set)!.add(key)
  }
  for (const p of prints!) {
    const scans = sets.get(p.set)!
    if (scans.size > 1) variants.set(p.code, [...scans].indexOf(p.imageCode) + 1)
  }
  if (images.size > 1) groups.set(id, [...images.values()])
}

export const hasPrintChoices = (card: Card) => groups.has(card.id)
const printName = ({ set, code }: Pick<CardPrinting, 'set' | 'code'>, t: Translate) =>
  t(catalogKey(setNames[set] ?? prettify(set))) + (variants.has(code) ? ' #' + variants.get(code) : '')

export function PrintZoom({ card, art, print, close }: {
  card: Card; art: string; print?: CardPrinting; close: () => void
}) {
  const { t, title } = useLanguage()
  const format = useArtFormat(card)
  const { code } = usePrintSelection(card)
  const current = print ?? selectedPrint(card, format, code)
  const name = printName(current, t)
  return <Modal label={title(card) + ' · ' + name} close={close}>
    {variants.has(current.code) && <span className="printVariant">{name}</span>}
    <CardPrint className="printZoom" art={art} alt={title(card)} />
  </Modal>
}

type Selection = {
  card: Card
  code?: string | null
  format?: string
  choose: (code: string | null) => void
  close: () => void
}

// Keep the exact tile URL while inspecting it, even if the archive's
// immutable URLs finish downloading between opening the two dialogs.
function InspectTile({ card, print, art, label }: {
  card: Card; print: CardPrinting; art: string; label: string
}) {
  const [zoom, show] = useState(false)
  return <>
    <button type="button" className="printInspect" aria-haspopup="dialog" aria-label={label}
      onClick={e => { e.currentTarget.focus({ preventScroll: true }); show(true) }}>
      <Glyph name="launch" />
    </button>
    {zoom && createPortal(<PrintZoom card={card} art={art} print={print} close={() => show(false)} />, document.body)}
  </>
}

function PrintPicker({ card, code, format, choose, close }: Selection) {
  const { t, title, locale } = useLanguage()
  const help = useId()
  const automatic = defaultCardPrint(card, format)
  const options = groups.get(card.id)!
  const label = t('Card art') + ' · ' + title(card)
  const select = (value: string | null) => { choose(value); close() }
  return createPortal(<Modal label={label} close={close}>
    <section className="printPicker" data-count={Math.min(options.length, 4)} data-type={card.type}>
      <header><h2>{cardLabel(title(card))}</h2><SettingsHelp id={help} label={t('Card art')} help={t(printHelp)} /></header>
      <button className="printAuto" type="button" aria-pressed={!code} aria-describedby={help + '-note'}
        onClick={() => select(null)}>
        <span>{t('Follow card pool')}</span>
        {(format || variants.has(automatic)) && <small>{printName(selectedPrint(card, format), t)}</small>}
        {!code && <Glyph name="check" />}
      </button>
      <div className="printOptions">
        {options.map(group => {
          const selected = group.find(p => p.code === code)
          const print = selected ?? group.find(p => p.code === automatic) ?? group[0]
          const art = printArt(print.code, locale)
          const sets = [...new Set(group.map(p => printName(p, t)))].join(' · ')
          const caption = (variants.has(print.code) && copyCaptions[print.code]?.[locale]) ||
            printedArtist(print.code) || print.artist
          return <div className="printTile" key={group[0].code}>
            <button type="button" className="printUse" aria-pressed={!!selected}
              onClick={() => select(print.code)}>
              <img src={art} alt="" />
              <span>{sets}</span>
              {caption && <small>{caption}</small>}
              {selected && <Glyph name="check" />}
            </button>
            <InspectTile card={card} print={print} art={art} label={t('View full card') + ' · ' + sets} />
          </div>
        })}
      </div>
    </section>
  </Modal>, document.body)
}

export function DetailsPrint({ card, status }: { card: Card; status: string }) {
  const { t } = useLanguage()
  const choices = useContext(PrintChoices)
  const format = useArtFormat(card)
  const [open, show] = useState(false)
  const { code, locked } = usePrintSelection(card)
  const print = selectedPrint(card, format, code)
  const set = printName(print, t)
  // Details displays every face together. A reverse can have its own
  // illustrator even when the printing has only one catalog number.
  const artist = [...new Set([
    printedArtist(print.code) ?? print.artist,
    ...card.faces.map((_, i) => printedArtist(print.code + '/' + (i + 1))),
  ].filter(Boolean))].join(' · ')
  const credit = <small>{status} · {set}{artist && ' · ' + artist}</small>
  if (locked || !choices || !hasPrintChoices(card)) return credit
  return <div className="printCredit">
    {credit}
    <button type="button" className="bare choosePrint" aria-haspopup="dialog" onClick={e => {
      e.currentTarget.focus({ preventScroll: true })
      show(true)
    }}><Glyph name="deck" />{t('Card art')}<Glyph name="chevron" /></button>
    {open && <PrintPicker card={card} format={format} code={code}
      choose={code => choices.setPrintings({ [card.id]: code })} close={() => show(false)} />}
  </div>
}

const PrintRow = memo(function PrintRow({ card, code, show }: {
  card: Card; code?: string | null; show: (c: Card) => void
}) {
  const { t, title, locale } = useLanguage()
  const print = cardPrintings[card.id]!.find(p => p.code === code)
  return <button type="button" className="pcPrint" data-pinned={!!print || undefined}
    aria-description={t(print ? 'Pinned' : 'Follow card pool')}
    aria-haspopup="dialog" onClick={e => { e.currentTarget.focus({ preventScroll: true }); show(card) }}>
    <span className="pcPrintThumb" data-type={card.type}>
      <IdentityImage lazy src={printArt(print?.code ?? card.code, locale)} />
    </span>
    <span>{cardLabel(title(card))}{(print || variants.has(card.code)) && <small>{printName(print ?? card, t)}</small>}</span>
    <Glyph name={print ? 'check' : 'chevron'} />
  </button>
})

export function PrintGallery({ printings, setPrintings }: Choices) {
  const language = useLanguage()
  const { t, title, locale } = language
  const [query, search] = useState('')
  const [pinned, filter] = useState(false)
  const [active, show] = useState<Card>()
  const input = useRef<HTMLInputElement>(null)
  const results = useRef<HTMLDivElement>(null)
  const cards = useMemo(() => {
    const order = new Intl.Collator(locale)
    return [...groups.keys()].map(id => workshopCards[id]).sort((a, b) => order.compare(title(a), title(b)))
  }, [title, locale])
  const chosen = useMemo(() => cards.filter(c => printings[c.id]), [cards, printings])
  const list = pinned ? chosen : cards
  const hits = useMemo(() => query.trim() ? searchTitles(query, list, language) : list,
    [query, list, language])
  // Opening a picker or returning from it leaves the scrolled gallery alone.
  const rows = useMemo(() => <div className="pcPrintResults" ref={results}>
    {!hits.length && <p role="status">{t('No matching cards')}</p>}
    {hits.map(card => <PrintRow key={card.id} card={card} code={printings[card.id]} show={show} />)}
  </div>, [hits, printings, t])
  function find(q: string) {
    search(q)
    results.current!.scrollTop = 0
  }
  return <section className="pcPrintGallery" aria-label={t('Card art')}>
    <div className="pcPrintSearch">
      <div className="ws-search">
        <Glyph name="search" />
        <input ref={input} type="search" aria-label={t('Search cards')} placeholder={t('Search cards')}
          value={query} onChange={e => find(e.target.value)} onKeyDown={e => {
            if (e.nativeEvent.isComposing) return
            if (e.key === 'Escape' && query) { e.preventDefault(); e.stopPropagation(); find('') }
            if (e.key === 'Enter' && hits.length === 1) { e.preventDefault(); show(hits[0]) }
          }} />
        {query && <button aria-label={t('Clear search')} onClick={() => { find(''); input.current?.focus() }}>
          <Glyph name="close" />
        </button>}
      </div>
      <button type="button" aria-pressed={pinned} onClick={() => { filter(!pinned); find(query) }}>
        {t('Pinned')} · {chosen.length}
      </button>
    </div>
    {rows}
    {active && <PrintPicker card={active} code={printings[active.id]}
      choose={code => {
        setPrintings({ [active.id]: code })
        if (pinned && !code) requestAnimationFrame(() => input.current?.focus())
      }} close={() => show(undefined)} />}
  </section>
}
