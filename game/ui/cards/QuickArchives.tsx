import { cardLabel } from './names.ts'
import { memo, useCallback, useLayoutEffect, useMemo, useState } from 'react'
import type { Action, ArchivesOffer, Face, View } from '../../types.ts'
import type { NativeDisabled } from '../disabled.ts'
import { useLanguage } from '../i18n/language.tsx'
import { Glyph } from '../icons.tsx'
import { SettingsHelp } from '../SettingsHelp.tsx'
import { Modal, richText } from '../shared.tsx'
import { awardMessage, type Award } from '../table/agendaFeedback.ts'
import type { cardChoices } from '../table/board.ts'
import { cardLocations, rigCopies } from '../table/choiceLabels.ts'
import { useFaceArt } from '../table/presentation.ts'
import { latestArchivesFlips } from '../table/zoneMoves.ts'
import { ArchivesReview } from '../table/ArchivesReview.tsx'
import type { BoardControls } from '../table/useTableControls.ts'
import { CopyBadge } from './CopyBadge.tsx'
import { useArchivesOrder } from './useArchivesOrder.ts'
import { useArchivesDrag } from './useArchivesDrag.ts'
import { ArchivesMotion } from './archivesMotion.ts'
import './quickArchives.css'

type Tool = ArchivesOffer['tools'][number]
export function ArchivesFlipCount({ view }: { view: View }) {
  const { t } = useLanguage()
  const [review, show] = useState(false)
  const server = view.run?.replacement?.target ?? view.run?.server
  const faces = useMemo(() => server === 'archives' || view.archivesQuote ? latestArchivesFlips(view) : undefined, [view, server])
  if (!faces?.length) return null
  return <>
    <button className="bare archivesFlipCount" data-picker-review aria-haspopup="dialog"
      aria-label={t('View all') + ' · ' + t('Faceup') + ' +' + faces.length}
      onClick={() => show(true)}>
      {t('Faceup')} +{faces.length}<Glyph name="chevron" />
    </button>
    {review && <ArchivesReview faces={faces} close={() => show(false)} />}
  </>
}

type Menu = { a: Action; tools: Tool[] }
type Items = NonNullable<ReturnType<typeof cardChoices>>['items']
type Controls = {
  inspect: (face: Face) => void
  manual: () => void
  disabled: NativeDisabled
}

function sources(v: View, items: Items) {
  const tools = [...new Map(items.flatMap(({ a }) => a.archives?.tools ?? []).map(s => [s.uid, s])).values()]
  // Follow the action columns even if the first card only offers Remove.
  tools.sort((a, b) => Number(a.action === 'remove') - Number(b.action === 'remove'))
  const places = cardLocations(v)
  const source = (s: Tool) => places.get(s.uid)?.face ?? s
  const copies = rigCopies(v.rig)
  const discards = rigCopies(v.corp.discard)
  const flipped = new Set(latestArchivesFlips(v)?.map(f => f.uid))
  return { tools, places, source, copies, discards, flipped }
}

function useArchivesLabels({ source, copies }: ReturnType<typeof sources>) {
  const { title, t } = useLanguage()
  const art = useFaceArt()
  const toolName = (s: Tool) => cardLabel(title(source(s))) + (copies.has(s.uid) ? ' #' + copies.get(s.uid) : '')
  const action = (s: Tool) => t(s.action === 'remove' ? 'Remove' : 'Host')
  function portrait(f: Face, copy?: number, flipped = 0) {
    return <span className="quickPortrait" title={flipped ? t('Faceup') + ' +' + flipped : undefined}>
      <img src={art(f)} alt="" draggable={false} loading="lazy" /><CopyBadge copy={copy} />
      {flipped > 0 && <span className="archivesFlipBadge" aria-hidden="true">+{flipped}</span>}
    </span>
  }
  return { art, portrait, toolName, action }
}

// Ordering the list doesn't change an individual verb. Keep the artwork
// and controls mounted and submit the represented copy's current offer.
const ArchiveRow = memo(function ArchiveRow({
  a, item, open, first, info, inspect, disabled, expand, ask, select,
}: Omit<Controls, 'manual'> & {
  a: Action; item: Items[number]; open: boolean; first: boolean
  info: ReturnType<typeof sources>
  expand: (key: string) => void
  ask: (menu: Menu) => void
  select: (a: Action, tool?: Tool) => void
}) {
  const { t, title, label } = useLanguage()
  const { art, portrait, toolName, action } = useArchivesLabels(info)
  const { discards, places } = info
  const many = item.copies.length > 1
  const f = a.card && places.get(a.card)?.face || item.face
  const name = f.id ? cardLabel(title(f)) : label(a)
  const copy = !many || open ? discards.get(f.uid) : undefined
  const spoken = name + (copy ? ' #' + copy : '')
  // A group can show an old face while other copies just turned over.
  // Keep its total visible, then identify the exact copies on expansion.
  const flipped = many && !open ? item.copies.filter(c => c.card && info.flipped.has(c.card)).length
    : Number(info.flipped.has(f.uid))
  const flipLabel = flipped ? ' · ' + t('Faceup') + ' +' + flipped : ''
  const offer = a.archives
  return <>
    <div className="quickCardName">
      {f.id ? <button className="bare" aria-label={t('Inspect') + ' ' + spoken + flipLabel}
        aria-haspopup="dialog" data-preview={art(f)} onClick={() => inspect(f)}>
        {portrait(f, copy, flipped)}
        <span>{name}</span>
      </button> : name}
      {many && first && <button className="bare" aria-expanded={open}
        aria-label={t(open ? 'Hide copies' : 'Show copies') + ' · ' + spoken + (open ? '' : flipLabel)}
        onClick={() => expand(item.a.key)}>
        ×{item.copies.length} <Glyph name="chevron" />
      </button>}
    </div>
    <div className="quickActions">
      {(['access', 'host', 'remove'] as const).map(verb => {
        const choices = offer?.tools.filter(s => s.action === verb) ?? []
        if (verb !== 'access' && !choices.length) return
        const option = choices.length === 1 ? choices[0] : undefined
        const ambiguous = choices.length > 1
        const pause = !ambiguous && !(option ? option.safe : offer?.safe)
        const caption = verb === 'access' ? (offer?.steal ? t('Steal') : t('Access')) : action(choices[0])
        const desc = [verb === 'remove' ? t('Remove from game') : caption, spoken,
          option && toolName(option), option?.price && t('Pay {0}₡', { 0: option.price }), pause && t('Pause')]
          .filter(Boolean).join(' · ')
        return <button key={verb} data-quick-verb={verb} data-verb={verb}
          data-shortcut-command={!ambiguous ? verb + '/' + a.key : undefined}
          aria-label={desc} aria-haspopup={ambiguous ? 'dialog' : undefined} disabled={disabled}
          onClick={() => ambiguous ? ask({ a, tools: choices }) : select(a, option)}>
          <span>{caption}{ambiguous && '…'}
            {!!option?.price && richText(' ' + option.price + '₡')}</span>
          {pause && <small>{t('Pause')}</small>}
        </button>
      })}
    </div>
  </>
})

export const QuickArchives = memo(function QuickArchives({ board, items, award, inspect, manual, disabled }: Controls & {
  board: BoardControls; items: Items; award?: Award
}) {
  const { t, title, label, quantity, translate } = useLanguage()
  const { v } = board
  const info = useMemo(() => sources(v, items), [v, items])
  const { tools, source, copies } = info
  const { art, portrait, toolName, action } = useArchivesLabels(info)
  const timing = (s: Tool) => t(s.replace ? 'Instead of access' : 'On access')
  const [pendingTool, setTool] = useState<{ menu: Menu; quote: string }>()
  const ask = useCallback((menu: Menu) => setTool({ menu, quote: v.archivesQuote! }), [v.archivesQuote])
  const menu = pendingTool?.quote === v.archivesQuote ? pendingTool?.menu : undefined
  const { rows, move, expand } = useArchivesOrder(board, items)
  const keys = useMemo(() => rows.map(({ a }) => a.key), [rows])
  const drag = useArchivesDrag(keys, move, disabled, v.archivesQuote)
  useLayoutEffect(() => {
    const dialog = drag.list.current?.closest('dialog')
    if (dialog?.open && document.activeElement === document.body) dialog.focus({ preventScroll: true })
  }, [v.archivesQuote])
  const actions = rows.flatMap(row => row.copies)
  // Never skip a card further up the list. Only the first unsafe access
  // can be started, and only with a current quote. A root or facedown
  // choice at the head uses its ordinary command on its own.
  const stop = actions.findIndex(a => !a.archives?.safe)
  const count = stop < 0 ? actions.length : Math.max(1, stop + Number(!!actions[stop].archives))
  const submit = useCallback((actions: Action[], tool?: Tool) => {
    const [a] = actions
    setTool(undefined)
    if (!a.archives) return board.pressed(a.key)
    const picks = tool ? [{ key: a.key, source: tool.uid }] : actions.map(a => ({ key: a.key }))
    board.pressed(a.key, false, { archives: { quote: v.archivesQuote!, picks } })
  }, [board.pressed, v.archivesQuote])
  const select = useCallback((a: Action, tool?: Tool) => submit([a], tool), [submit])
  function toolDetails(s: Tool, showPause?: boolean) {
    return <>
      {portrait(source(s), copies.get(s.uid))}
      <span><b>{cardLabel(title(source(s)))}</b><small>{action(s)}{s.price > 0 && richText(' · ' + s.price + '₡')}
        {' · '}{timing(s)}{showPause && !s.safe && ' · ' + t('Pause')}</small></span>
    </>
  }
  let n = 1
  const help = t('Tap an action to use it now. Access in order skips Host and Remove.') +
    (rows.length > 1 ? ' ' + t('Drag or tap numbers to reorder.') : '')
  return <section className="quickArchives" aria-busy={disabled} {...drag.guards}>
    <header>
      <div className="archivesHeadingHelp">
        <h2>{t('Breach Archives')}</h2>
        <SettingsHelp id="archives-order" label={t('Quick picks')} help={help} />
        <ArchivesFlipCount view={v} />
      </div>
      <div className="quickTabs">
        <button aria-pressed="true" data-archives-quick>{t('Quick picks')}</button>
        <button aria-pressed="false" data-archives-manual onClick={manual}>{t('One at a time')}</button>
      </div>
    </header>
    {!!tools.length && <div className="quickSources">
      {tools.map(s => <button key={s.uid} className="bare" data-verb={s.action}
        aria-label={t('Inspect') + ' ' + toolName(s)} aria-haspopup="dialog" data-preview={art(source(s))}
        onClick={() => inspect(source(s))}>
        {toolDetails(s)}
      </button>)}
    </div>}
    <ol className="quickCards" ref={drag.list} aria-label={t('Resolve from top to bottom')}
      aria-describedby="archives-order-note">
      {rows.map(({ item, a, open, copies }) => {
        const first = a.key === item.a.key
        const number = copies.length === 1 ? String(n) : n + '–' + (n + copies.length - 1)
        n += copies.length
        const name = item.face.id ? cardLabel(title(item.face)) : label(a)
        return <li key={a.card ?? a.key} {...drag.row(a.key)} data-split={!first || undefined}
          data-archives-key={a.key} data-archive-uid={a.pickByTitle ? a.card : undefined}>
          <button {...drag.handle(a.key, number + ' · ' + name)}>{number}</button>
          <ArchiveRow a={a} item={item} open={open} first={first}
            info={info} inspect={inspect} disabled={disabled}
            expand={expand} ask={ask} select={select} />
        </li>
      })}
    </ol>
    <footer>
      <span aria-live="polite">{quantity(actions.length, 'card')}{' '}
        {award?.kind === 'steal' && <b className="archivesAward" data-agenda={award.uid ?? award.id}>
          {translate(awardMessage(award))}
        </b>}
      </span>
      {actions.length > 1 && <button data-rest-archives data-shortcut-command={'archives/' + v.archivesQuote}
        className="primary" disabled={disabled} onClick={() => submit(actions.slice(0, count))}>
        {count === actions.length ? t('Access all') : t('Access {0}', { 0: count })}
        {!actions[count - 1].archives?.safe && ' · ' + t('Pause')}
      </button>}
    </footer>
    <ArchivesMotion list={drag.list} rows={rows} quote={v.archivesQuote!} />
    {menu && <Modal close={() => setTool(undefined)} label={label(menu.a)}>
      <div className="quickTools">
        <h2>{action(menu.tools[0])} · {label(menu.a)}</h2>
        {menu.tools.map(s => <button key={s.uid} data-tool={s.uid} data-verb={s.action}
          data-shortcut-command={s.uid + '/' + menu.a.key}
          disabled={disabled}
          aria-label={[toolName(s), timing(s), s.price && t('Pay {0}₡', { 0: s.price }), !s.safe && t('Pause')].filter(Boolean).join(' · ')}
          onClick={() => select(menu.a, s)}>
          {toolDetails(s, true)}
        </button>)}
      </div>
    </Modal>}
  </section>
})
