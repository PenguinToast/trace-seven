import { cardLabel } from './names.ts'
import { memo, useCallback, useMemo, useState } from 'react'
import type { Action, ArchivesOffer, Face, View } from '../../types.ts'
import { type NativeDisabled, visibleLimit } from '../disabled.ts'
import { useLanguage } from '../i18n/language.tsx'
import { Glyph } from '../icons.tsx'
import { Modal, richText } from '../shared.tsx'
import type { cardChoices } from '../table/board.ts'
import { cardLocations, rigCopies } from '../table/choiceLabels.ts'
import { useFaceArt } from '../table/presentation.ts'
import { archivesFlips } from '../table/zoneMoves.ts'
import type { BoardControls } from '../table/useTableControls.ts'
import { CopyBadge } from './CopyBadge.tsx'
import './quickArchives.css'

type Tool = ArchivesOffer['tools'][number]
export function ArchivesFlipCount({ view }: { view: View }) {
  const { t } = useLanguage()
  const count = useMemo(() => archivesFlips(view)?.length, [view])
  return count ? <span className="archivesFlipCount">{t('Faceup')} +{count}</span> : null
}

type Pick = { a: Action; tool?: Tool }
const safe = ({ a, tool }: Pick) => tool ? tool.safe : a.archives?.safe
const price = (p: Pick) => p.tool?.price ?? 0

type Menu = { a: Action; tools: Tool[] }
type Items = NonNullable<ReturnType<typeof cardChoices>>['items']
type Controls = {
  inspect: (face: Face) => void
  manual: () => void
  disabled: NativeDisabled
}

function sources(v: View, items: Items) {
  const tools = [...new Map(items.flatMap(({ a }) => a.archives?.tools ?? []).map(s => [s.uid, s])).values()]
  const places = cardLocations(v)
  const source = (s: Tool) => places.get(s.uid)?.face ?? s
  const copies = rigCopies(v.rig)
  const discards = rigCopies(v.corp.discard)
  const flipped = new Set(archivesFlips(v)?.map(f => f.uid))
  return { tools, places, source, copies, discards, flipped }
}

function selection(picks: Pick[], credits: number) {
  const order = new Map(picks.map((p, i) => [p.a.key, i + 1]))
  const used = new Map(picks.flatMap((p, i) => p.tool ? [[p.tool.uid, i + 1] as const] : []))
  const cost = picks.reduce((sum, p) => sum + price(p), 0)
  const paused = picks.some(p => !safe(p))
  // An individually quoted use can have additional funding options. Never
  // promise those same funds twice in a combined request.
  function allowed(a: Action, tool?: Tool) {
    const n = order.get(a.key)
    if (tool && used.has(tool.uid) && used.get(tool.uid) !== n) return false
    if (paused && !n) return false
    if (n && n !== picks.length && !safe({ a, tool })) return false
    const other = cost - (n ? price(picks[n - 1]) : 0)
    return !tool?.price || !other || other + tool.price <= credits
  }
  return { order, used, cost, paused, allowed }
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

// Pass the three eligibility results, not the whole draft. Reserving the
// last Host can change other rows, but picking Access usually changes one.
const ArchiveRow = memo(function ArchiveRow({
  a, item, open, selected, pick, order, access, host, remove, info, inspect, manual, disabled, expand, ask, select,
}: Controls & {
  a: Action; item: Items[number]; open: boolean; selected: boolean
  pick?: Pick; order?: number; access: boolean; host: boolean; remove: boolean
  info: ReturnType<typeof sources>
  expand: (key: string) => void
  ask: (menu: Menu) => void
  select: (a: Action, tool?: Tool) => void
}) {
  const { t, title, label } = useLanguage()
  const { art, portrait, toolName, action } = useArchivesLabels(info)
  const { source, copies, discards, places } = info
  const key = item.a.key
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
  return <div data-split={a.key !== key || undefined} data-archives-key={a.key}
    data-archive-uid={a.pickByTitle ? a.card : undefined} data-picked={!!pick || undefined}>
    <div className="quickCardName">
      {f.id ? <button className="bare" aria-label={t('Inspect') + ' ' + spoken + flipLabel}
        aria-haspopup="dialog" data-preview={art(f)} onClick={() => inspect(f)}>
        {portrait(f, copy, flipped)}
        <span>{name}
          {pick?.tool && <small data-verb={pick.tool.action}>
            {copies.has(pick.tool.uid) && portrait(source(pick.tool), copies.get(pick.tool.uid))}
            {cardLabel(title(source(pick.tool)))}
          </small>}
        </span>
      </button> : name}
      {many && a.key === key && !selected && <button className="bare" aria-expanded={open}
        aria-label={t(open ? 'Hide copies' : 'Show copies') + ' · ' + spoken + (open ? '' : flipLabel)}
        onClick={() => expand(key)}>
        ×{item.copies.length} <Glyph name="chevron" />
      </button>}
    </div>
    <div className="quickActions">
      {!offer ? <button onClick={manual}>{t('One at a time')}</button> :
        (['access', 'host', 'remove'] as const).map(verb => {
          const choices = offer.tools.filter(s => s.action === verb)
          if (verb !== 'access' && !choices.length) return
          const active = !!pick && (pick.tool?.action ?? 'access') === verb
          const option = active ? pick?.tool : choices.length === 1 ? choices[0] : undefined
          const ambiguous = !active && choices.length > 1
          const pause = !ambiguous && !safe({ a, tool: option })
          const enabled = verb === 'access' ? access : verb === 'host' ? host : remove
          const caption = verb === 'access' ? (offer.steal ? t('Steal') : t('Access')) : action(choices[0])
          const desc = [active && order, verb === 'remove' ? t('Remove from game') : caption, spoken,
            option && toolName(option), option?.price && t('Pay {0}₡', { 0: option.price }), pause && t('Pause')]
            .filter(Boolean).join(' · ')
          return <button key={verb} data-quick-verb={verb} data-verb={verb} aria-pressed={active}
            aria-label={desc} aria-haspopup={ambiguous ? 'dialog' : undefined}
            disabled={disabled || visibleLimit(!enabled, 'selection')}
            onClick={() => ambiguous ? ask({ a, tools: choices }) : select(a, option)}>
            <span>{active && <strong>{order}</strong>}{caption}{ambiguous && '…'}
              {!!option?.price && richText(' ' + option.price + '₡')}</span>
            {pause && <small>{t('Pause')}</small>}
          </button>
        })}
    </div>
  </div>
})

export const QuickArchives = memo(function QuickArchives({ board, items, inspect, manual, disabled }: Controls & {
  board: BoardControls; items: Items
}) {
  const { t, title, label, quantity } = useLanguage()
  const { v } = board
  const info = useMemo(() => sources(v, items), [v, items])
  const { tools, source, copies } = info
  const { art, portrait, toolName, action } = useArchivesLabels(info)
  const timing = (s: Tool) => t(s.replace ? 'Instead of access' : 'On access')
  const credits = v.runner.credits + (v.run?.credits ?? 0)
  const [picks, setPicks] = useState<Pick[]>([])
  const [expanded, setExpanded] = useState(() => new Set<string>())
  const [menu, ask] = useState<Menu>()
  const { order, used, cost, paused, allowed } = useMemo(() => selection(picks, credits), [picks, credits])
  const remaining = items.flatMap(item => item.copies).filter(a => !order.has(a.key))
  const rest = paused ? [] : remaining.filter(a => a.archives?.safe)
  const all = rest.length === remaining.length

  const expand = useCallback((key: string) => setExpanded(current => {
    const next = new Set(current)
    if (!next.delete(key)) next.add(key)
    return next
  }), [])
  const select = useCallback((a: Action, tool?: Tool) => {
    ask(undefined)
    setPicks(current => {
      const previous = current.find(p => p.a.key === a.key)
      if (previous && previous.tool?.uid === tool?.uid) return current.filter(p => p !== previous)
      if (!selection(current, credits).allowed(a, tool)) return current
      const pick = { a, tool }
      return previous ? current.map(p => p === previous ? pick : p) : [...current, pick]
    })
  }, [credits])
  function submit(includeRest: boolean) {
    const archives = [
      ...picks.map(p => p.tool ? { key: p.a.key, source: p.tool.uid } : { key: p.a.key }),
      ...(includeRest ? rest.map(a => ({ key: a.key })) : []),
    ]
    board.pressed(archives[0].key, false, { archives: { quote: v.archivesQuote!, picks: archives } })
  }
  function toolDetails(s: Tool, showPause?: boolean) {
    return <>
      {portrait(source(s), copies.get(s.uid))}
      <span><b>{cardLabel(title(source(s)))}</b><small>{action(s)}{s.price > 0 && richText(' · ' + s.price + '₡')}
        {' · '}{timing(s)}{showPause && !s.safe && ' · ' + t('Pause')}</small></span>
    </>
  }
  return <section className="quickArchives">
    <header>
      <h2>{t('Breach Archives')}<ArchivesFlipCount view={v} /></h2>
      <div className="quickTabs">
        <button aria-pressed="true" data-archives-quick>{t('Quick picks')}</button>
        <button aria-pressed="false" data-archives-manual onClick={manual}>{t('One at a time')}</button>
      </div>
    </header>
    {!!tools.length && <div className="quickSources">
      {tools.map(s => <button key={s.uid} className="bare" data-verb={s.action}
        aria-label={t('Inspect') + ' ' + toolName(s)} aria-haspopup="dialog" data-preview={art(source(s))}
        onClick={() => inspect(source(s))}>
        {toolDetails(s)}{used.has(s.uid) && <strong>{used.get(s.uid)}</strong>}
      </button>)}
    </div>}
    <p aria-live="polite">{paused ? t('This access is last. Review the board before continuing.')
      : t('Choose in order. Access declines these abilities. Stops for other decisions.')}</p>
    <div className="quickCards">
      {items.flatMap(item => {
        const selected = item.copies.some(a => order.has(a.key))
        const open = item.copies.length > 1 && (expanded.has(item.a.key) || selected)
        return (open ? item.copies : [item.a]).map(a => {
          const n = order.get(a.key)
          const options = a.archives?.tools
          return <ArchiveRow key={a.key} item={item} a={a} open={open} selected={selected}
            order={n} pick={n ? picks[n - 1] : undefined} access={allowed(a)}
            host={!!options?.some(s => s.action === 'host' && allowed(a, s))}
            remove={!!options?.some(s => s.action === 'remove' && allowed(a, s))}
            info={info} inspect={inspect} manual={manual} disabled={disabled}
            expand={expand} ask={ask} select={select} />
        })
      })}
    </div>
    <footer>
      {!!picks.length && <button data-clear-archives aria-label={t('Clear picks')} title={t('Clear picks')}
        onClick={() => setPicks([])}><Glyph name="undo" /></button>}
      <span aria-live="polite">{cost ? richText(t('Pay {0}₡', { 0: cost }) + ' · ' + t('{0}₡ in pool', { 0: credits }))
        : quantity(remaining.length + picks.length, 'card')}</span>
      {!!picks.length && <button data-resolve-archives className={!rest.length ? 'primary' : undefined}
        disabled={disabled} onClick={() => submit(false)}>{t('Resolve {0}', { 0: picks.length })}</button>}
      {!!rest.length && <button data-rest-archives className="primary" disabled={disabled} onClick={() => submit(true)}>
        {picks.length ? all ? t('Resolve & access rest') : t('Resolve & access {0}', { 0: rest.length })
          : all ? t('Access all') : t('Access {0}', { 0: rest.length })}
      </button>}
    </footer>
    {menu && <Modal close={() => ask(undefined)} label={label(menu.a)}>
      <div className="quickTools">
        <h2>{action(menu.tools[0])} · {label(menu.a)}</h2>
        {menu.tools.map(s => <button key={s.uid} data-tool={s.uid} data-verb={s.action}
          disabled={disabled || visibleLimit(!allowed(menu.a, s), 'selection')}
          aria-label={[toolName(s), timing(s), s.price && t('Pay {0}₡', { 0: s.price }), !s.safe && t('Pause')].filter(Boolean).join(' · ')}
          onClick={() => select(menu.a, s)}>
          {toolDetails(s, true)}{used.has(s.uid) && <strong>{used.get(s.uid)}</strong>}
        </button>)}
      </div>
    </Modal>}
  </section>
})
