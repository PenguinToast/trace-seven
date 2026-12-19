import { useLanguage } from '../i18n/language.tsx'
import { useLayoutEffect, useState, type RefObject } from 'react'
import type { Side } from '../../types.ts'
import { Glyph } from '../icons.tsx'
import { focusTarget, followPlay } from './focus.ts'
import { trackCrossings } from './useBoardGestureTips.ts'

// Reuse the turn caption to reach the other end of a short mat without
// moving the action buttons or spending a click.
export function TurnJump({ row, hasHand, canRun, onTip }: {
  row: RefObject<HTMLDivElement | null>
  hasHand: boolean
  canRun: boolean
  onTip?: (jump?: 'hand' | 'servers') => void
}) {
  const { t } = useLanguage()
  const [jump, setJump] = useState<'servers' | 'hand'>()
  useLayoutEffect(() => {
    const servers = row.current
    const arena = servers?.parentElement
    if (!arena || !servers) return
    const hand = hasHand && arena.querySelector('.hand')
    // A row of identical Run tabs can remain onscreen after the names
    // scroll away. Any readable target counts, even after a sideways pan.
    const names = canRun || onTip ? [...servers.querySelectorAll(canRun ? '.site.reachable .sitename' : '.sitename')] : []
    const crossings = onTip && hand && names.length ? trackCrossings(arena, onTip) : undefined
    const visible = new Set<Element>()
    // The table also contains a pinned fan outside the scrolling arena.
    const observer = new IntersectionObserver(entries => {
      for (const e of entries) {
        if (e.intersectionRatio >= .5) visible.add(e.target)
        else visible.delete(e.target)
      }
      const atServers = names.some(name => visible.has(name)), atHand = hand && visible.has(hand)
      const jump = canRun && names.length && !atServers ? 'servers' : hand && !atHand ? 'hand' : undefined
      setJump(jump)
      crossings?.observe(atHand ? 'hand' : atServers ? 'servers' : undefined, jump)
    }, { root: arena.parentElement, threshold: .5 })
    for (const name of names) observer.observe(name)
    if (hand) observer.observe(hand)
    if (!names.length && !hand) setJump(undefined)
    return () => { observer.disconnect(); crossings?.close() }
  }, [row, hasHand, canRun, onTip])
  if (!jump) return null
  const run = jump === 'servers'
  return <button className="bare runnerJump" aria-label={run ? t('Show servers to run') : t('Show hand')}
    onClick={e => {
      const target = row.current?.parentElement?.querySelector<HTMLElement>(
        run ? '.site.reachable .sitename' : '.hand .face',
      )
      if (!target || !e.detail) return focusTarget(target)
      followPlay(target)
      target.focus({ preventScroll: true })
    }}>
    <Glyph name={run ? 'up' : 'down'} />{t(run ? 'Servers' : 'Hand')}
  </button>
}

// Short landscape viewports show only part of the mat at once. These
// shortcuts move the viewport without selecting a card or changing priority.
export function BoardJumps({ side, close }: { side: Side; close?: () => void }) {
  const { t } = useLanguage()
  type Zone = ['Servers' | 'Rig' | 'HQ' | 'Grip', string]
  const servers: Zone = ['Servers', '.serverrow'], rig: Zone = ['Rig', '.rig']
  const zones = side === 'corp' ? [rig, servers] : [servers, rig]
  zones.push([side === 'corp' ? 'HQ' : 'Grip', '.hand, .discardHand'])
  return (
    <div className="boardJumps" data-show={t('Show')} role="group" aria-label={t('Jump to board area')}>
      {zones.map(([name, selector]) => (
        <button key={name} aria-label={t('Show {area}', { area: t(name) })} onClick={() => {
          const area = document.querySelector<HTMLElement>('.arena')?.querySelector(selector)
          close?.()
          requestAnimationFrame(() => area?.scrollIntoView({ block: 'center', inline: 'nearest' }))
        }}>{t(name)}</button>
      ))}
    </div>
  )
}
