import { useState } from 'react'
import type { Action, ArchivesOffer, Face } from '../../types.ts'
import { type NativeDisabled, visibleLimit } from '../disabled.ts'
import { useLanguage } from '../i18n/language.tsx'
import { Glyph } from '../icons.tsx'
import { Modal, richText } from '../shared.tsx'
import type { cardChoices } from '../table/board.ts'
import { cardLocations, rigCopies } from '../table/choiceLabels.ts'
import { useFaceArt } from '../table/presentation.ts'
import type { BoardControls } from '../table/useTableControls.ts'
import { CopyBadge } from './CopyBadge.tsx'
import './quickArchives.css'

type Tool = ArchivesOffer['tools'][number]
type Pick = { a: Action; tool?: Tool }
const safe = ({ a, tool }: Pick) => tool ? tool.safe : a.archives?.safe
const price = (p: Pick) => p.tool?.price ?? 0

export function QuickArchives({ board, items, inspect, manual, disabled }: {
  board: BoardControls
  items: NonNullable<ReturnType<typeof cardChoices>>['items']
  inspect: (face: Face) => void
  manual: () => void
  disabled: NativeDisabled
}) {
  const { t, title, label, quantity } = useLanguage()
  const art = useFaceArt()
  const { v } = board
  const [picks, setPicks] = useState<Pick[]>([])
  const [expanded, expand] = useState<string[]>([])
  const [menu, ask] = useState<{ a: Action; tools: Tool[] }>()
  const byKey = new Map(picks.map(p => [p.a.key, p]))
  const used = new Map(picks.flatMap(p => p.tool ? [[p.tool.uid, p] as const] : []))
  const tools = [...new Map(items.flatMap(({ a }) => a.archives?.tools ?? []).map(s => [s.uid, s])).values()]
  const places = cardLocations(v)
  const source = (s: Tool) => places.get(s.uid)?.face ?? s
  const copies = rigCopies(v.rig)
  const toolName = (s: Tool) => title(source(s)) + (copies.has(s.uid) ? ' #' + copies.get(s.uid) : '')
  const discards = rigCopies(v.corp.discard)
  const action = (s: Tool) => t(s.action === 'remove' ? 'Remove' : 'Host')
  const timing = (s: Tool) => t(s.replace ? 'Instead of access' : 'On access')
  const cost = picks.reduce((sum, p) => sum + price(p), 0)
  const credits = v.runner.credits + (v.run?.credits ?? 0)
  const paused = picks.some(p => !safe(p))
  const remaining = items.flatMap(item => item.copies).filter(a => !byKey.has(a.key))
  const rest = paused ? [] : remaining.filter(a => a.archives?.safe)
  const all = rest.length === remaining.length

  // An individually quoted use can have additional funding options. Never
  // promise those same funds twice in a combined request.
  function allowed(p: Pick) {
    const previous = byKey.get(p.a.key)
    if (p.tool && used.has(p.tool.uid) && used.get(p.tool.uid) !== previous) return false
    if (paused && !previous) return false
    if (!safe(p) && previous && previous !== picks.at(-1)) return false
    const other = cost - (previous ? price(previous) : 0)
    return !price(p) || !other || other + price(p) <= credits
  }
  function select(a: Action, tool?: Tool) {
    ask(undefined)
    const previous = byKey.get(a.key)
    const pick = { a, tool }
    if (previous && previous.tool?.uid === tool?.uid) setPicks(picks.filter(p => p !== previous))
    else if (allowed(pick)) setPicks(previous ? picks.map(p => p === previous ? pick : p) : [...picks, pick])
  }
  function submit(includeRest: boolean) {
    const archives = [
      ...picks.map(p => p.tool ? { key: p.a.key, source: p.tool.uid } : { key: p.a.key }),
      ...(includeRest ? rest.map(a => ({ key: a.key })) : []),
    ]
    board.pressed(archives[0].key, false, { archives: { quote: v.archivesQuote!, picks: archives } })
  }
  function portrait(f: Face, copy?: number) {
    return <span className="quickPortrait">
      <img src={art(f)} alt="" draggable={false} loading="lazy" /><CopyBadge copy={copy} />
    </span>
  }
  function toolDetails(s: Tool, showPause?: boolean) {
    return <>
      {portrait(source(s), copies.get(s.uid))}
      <span><b>{title(source(s))}</b><small>{action(s)}{s.price > 0 && richText(' · ' + s.price + '₡')}
        {' · '}{timing(s)}{showPause && !s.safe && ' · ' + t('Pause')}</small></span>
    </>
  }
  return <section className="quickArchives">
    <header>
      <h2>{t('Breach Archives')}</h2>
      <div className="quickTabs">
        <button aria-pressed="true" data-archives-quick>{t('Quick picks')}</button>
        <button aria-pressed="false" data-archives-manual onClick={manual}>{t('One at a time')}</button>
      </div>
    </header>
    {!!tools.length && <div className="quickSources">
      {tools.map(s => <button key={s.uid} className="bare" data-verb={s.action}
        aria-label={t('Inspect') + ' ' + toolName(s)} aria-haspopup="dialog" data-preview={art(source(s))}
        onClick={() => inspect(source(s))}>
        {toolDetails(s)}{used.has(s.uid) && <strong>{picks.indexOf(used.get(s.uid)!) + 1}</strong>}
      </button>)}
    </div>}
    <p aria-live="polite">{paused ? t('This access is last. Review the board before continuing.')
      : t('Choose in order. Access declines these abilities. Stops for other decisions.')}</p>
    <div className="quickCards">
      {items.flatMap(item => {
        const key = item.a.key
        const many = item.copies.length > 1
        const selected = item.copies.some(a => byKey.has(a.key))
        const open = many && (expanded.includes(key) || selected)
        return (open ? item.copies : [item.a]).map(a => {
          const f = a.card && places.get(a.card)?.face || item.face
          const name = f.id ? title(f) : label(a)
          const copy = !many || open ? discards.get(f.uid) : undefined
          const spoken = name + (copy ? ' #' + copy : '')
          const pick = byKey.get(a.key)
          const order = pick && picks.indexOf(pick) + 1
          const offer = a.archives
          return <div key={a.key} data-archives-key={a.key} data-picked={!!pick || undefined}>
            <div className="quickCardName">
              {f.id ? <button className="bare" aria-label={t('Inspect') + ' ' + spoken}
                aria-haspopup="dialog" data-preview={art(f)} onClick={() => inspect(f)}>
                {portrait(f, copy)}
                <span>{name}
                  {pick?.tool && <small data-verb={pick.tool.action}>
                    {copies.has(pick.tool.uid) && portrait(source(pick.tool), copies.get(pick.tool.uid))}
                    {title(source(pick.tool))}
                  </small>}
                </span>
              </button> : name}
              {many && a.key === key && !selected && <button className="bare" aria-expanded={open}
                aria-label={t(open ? 'Hide copies' : 'Show copies') + ' · ' + spoken}
                onClick={() => expand(open ? expanded.filter(x => x !== key) : [...expanded, key])}>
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
                  const enabled = ambiguous ? choices.some(tool => allowed({ a, tool })) : allowed({ a, tool: option })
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
          disabled={disabled || visibleLimit(!allowed({ a: menu.a, tool: s }), 'selection')}
          aria-label={[toolName(s), timing(s), s.price && t('Pay {0}₡', { 0: s.price }), !s.safe && t('Pause')].filter(Boolean).join(' · ')}
          onClick={() => select(menu.a, s)}>
          {toolDetails(s, true)}{used.has(s.uid) && <strong>{picks.indexOf(used.get(s.uid)!) + 1}</strong>}
        </button>)}
      </div>
    </Modal>}
  </section>
}
