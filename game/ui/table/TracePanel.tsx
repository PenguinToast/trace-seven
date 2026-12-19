import { visibleLimit } from '../disabled.ts'
import { msg } from '../../engine/messages.ts'
import { useLanguage } from '../i18n/language.tsx'
import { Select } from '../Select.tsx'
import { useMemo, useState, type CSSProperties, type ReactNode } from 'react'
import type { Action, Side, TraceBid } from '../../types.ts'
import { cards } from '../../catalog.ts'
import { Details, Modal, richText } from '../shared.tsx'
import { ChoiceSource } from '../cards/ChoiceSource.tsx'
import { displayKeywords, keywordText } from './keywordText.tsx'
import { traceOffers } from './traceBids.ts'
import type { BoardControls } from './useTableControls.ts'
import './tracePanel.css'

function Strength({ side, base, spent = 0, preview, scale, target }: {
  side: Side; base: number; spent?: number; preview: boolean; scale: number; target?: number
}) {
  const { t } = useLanguage()
  const pct = (n: number) => 100 * n / scale + '%'
  return <div className={'traceStrength ' + side}>
    <div>
      <span>{keywordText(side === 'corp' ? 'Corp trace' : 'Runner link')}</span>
      <span>{base} + {spent}{preview && ' ' + t('· Preview')}</span>
      <strong>{base + spent}</strong>
    </div>
    <div className="traceMeter" aria-hidden="true" style={{ '--cell': pct(1) } as CSSProperties}>
      <i style={{ width: pct(base) }} />
      <i data-proposed={preview || undefined} style={{ width: pct(spent) }} />
      {scale <= 16 && <span />}
      {target !== undefined && <b style={{ left: pct(target) }} />}
    </div>
  </div>
}

export function TracePanel({ bid, actions, board, sub, log }: {
  bid: TraceBid; actions: Action[]; board: BoardControls; sub?: number; log: ReactNode
}) {
  const language = useLanguage()
  const { t, phrase, translate } = language
  const { pressed, disabled, control } = board
  const { spends, match, zero, needed } = useMemo(() => traceOffers(bid, actions), [bid, actions])
  const [custom, showCustom] = useState(false)
  const [selected, select] = useState<number>()
  const [hover, preview] = useState<number>()
  const [detail, inspect] = useState(false)
  const card = cards[bid.id]
  const consequence = bid.consequenceMessage ? translate(bid.consequenceMessage) : bid.consequence
  const corp = bid.runnerFirst ? bid.runner !== undefined : bid.corp === undefined
  const adjust = corp || bid.runnerFirst || custom
  const offer = spends.find(a => a.mode === (adjust ? selected : hover)) ?? match ?? zero
  const amount = offer?.mode ?? 0
  const index = offer ? spends.indexOf(offer) : -1
  const max = spends.at(-1)?.mode ?? 0
  const paidTrace = corp ? amount : bid.corp ?? 0
  const paidLink = corp ? bid.runner ?? 0 : amount
  const trace = bid.base + paidTrace
  const link = bid.link + paidLink
  // Keep both scales aligned, even for large credit pools.
  const scale = Math.max(8, trace, link, Math.min(16, (corp ? bid.base : bid.link) + max))
  const verdict = bid.runnerFirst
    ? !corp ? msg('Corp bids next') : trace > link ? msg('Trace successful') : msg('Runner evades')
    : corp
    ? trace <= link ? msg('Runner can evade for free') : msg('Runner needs {0}₡ to tie', trace - link)
    : link === trace ? msg('Tie · Runner evades') : link > trace ? msg('Runner evades')
    : msg('Trace succeeds · {0}₡ to tie', needed)
  const available = !corp && !bid.runnerFirst && needed > max ? msg('{0}₡ available', max) : msg('{0}₡ left', max - amount)
  const strength = corp ? msg('Trace {0}', trace) : msg('Link {0}', link)
  function quick(a: NonNullable<typeof offer>, label: string) {
    return <button {...control(a)} className={a === match ? 'primary' : undefined}
      onClick={() => pressed(a.key)}
      onFocus={() => preview(a.mode)} onBlur={() => preview(undefined)}
      onPointerEnter={e => { if (e.pointerType === 'mouse') preview(a.mode) }}
      onPointerLeave={() => preview(undefined)}>
      {richText(label + ' · ' + a.mode + '₡')}
    </button>
  }
  return <section className="traceBid" data-trace-uid={bid.uid} aria-label={t('Trace')}>
    <header>
      <div className="traceSource">
        <ChoiceSource face={bid} onBoard suffix={sub !== undefined ? ' · #' + sub : undefined} inspect={() => inspect(true)} />
        <span>{offer ? corp ? t('Boost trace') : t('Boost link') : corp ? t('Corp bid') : t('Runner bid')}</span>
      </div>
      {log}
    </header>
    <div className="traceRisk">{t('If successful ·')} {displayKeywords(consequence, undefined, language, bid.consequence)}</div>
    <Strength side="corp" base={bid.base} spent={paidTrace} preview={corp && !!offer} scale={scale} />
    <Strength side="runner" base={bid.link} spent={paidLink} preview={!corp && !!offer} scale={scale} target={trace} />
    {offer && <fieldset disabled={disabled}>
      <div className="traceVerdict" aria-live="polite">
        <strong>{richText(translate(verdict))}</strong>
        <span>{richText(translate(available))}</span>
      </div>
      {adjust ? <>
        {spends.length > 1 && <div className="traceStep">
          <button aria-label={t('Spend one less')} disabled={visibleLimit(!index, 'position')} onClick={() => select(spends[index - 1].mode)}>−</button>
          <Select aria-label={t('Credits to spend')} value={amount} onChange={e => select(+e.target.value)}>
            {spends.map(a => <option key={a.key} value={a.mode}>{a.mode}₡</option>)}
          </Select>
          <button aria-label={t('Spend one more')} disabled={visibleLimit(amount === max, 'count')} onClick={() => select(spends[index + 1].mode)}>+</button>
        </div>}
        <div className="tracePair">
          {!corp && !bid.runnerFirst && <button className="bare" onClick={() => showCustom(false)}>{t('Back')}</button>}
          <button className="primary" {...control(offer)} onClick={() => pressed(offer.key)}>
            {richText(translate(msg('{0} · Spend {1}₡', strength, amount)))}
          </button>
        </div>
      </> : <>
        <div className="tracePair">
          {zero && zero !== match && quick(zero, t('Accept trace'))}
          {match && quick(match, link > trace && needed === 0 ? t('Evade') : phrase('Match', 'Match trace strength'))}
        </div>
        {spends.some(a => a !== zero && a !== match) &&
          <button className="bare" onClick={() => { preview(undefined); showCustom(true) }}>{t('Other amount…')}</button>}
      </>}
    </fieldset>}
    {detail && <Modal wide close={() => inspect(false)}><Details card={card} /></Modal>}
  </section>
}
