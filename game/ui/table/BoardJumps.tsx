import { useLayoutEffect, useState, type RefObject } from 'react'
import type { Side } from '../../types.ts'
import { Glyph } from '../icons.tsx'
import { focusTarget } from './focus.ts'

// On a short mat the Runner can see only their grip or only the servers.
// Reuse the turn caption for a jump to the other end, without moving any
// of the action buttons or spending a click.
export function RunnerJump({ row, hasHand }: { row: RefObject<HTMLDivElement | null>; hasHand: boolean }) {
  const [jump, setJump] = useState<'run' | 'hand'>()
  useLayoutEffect(() => {
    const servers = row.current
    const arena = servers?.parentElement
    if (!arena || !servers) return
    const hand = hasHand && arena.querySelector('.hand')
    const hidden = new Set<Element>()
    const observer = new IntersectionObserver(entries => {
      for (const e of entries) {
        if (e.isIntersecting) hidden.delete(e.target)
        else hidden.add(e.target)
      }
      setJump(hidden.has(servers) ? 'run' : hand && hidden.has(hand) ? 'hand' : undefined)
    }, { root: arena, rootMargin: '-32px 0px' })
    observer.observe(servers)
    if (hand) observer.observe(hand)
    return () => observer.disconnect()
  }, [row, hasHand])
  if (!jump) return <small>Your turn</small>
  const run = jump === 'run'
  return <button className="bare runnerJump" aria-label={run ? 'Show servers to run' : 'Show hand'}
    onClick={() => focusTarget(row.current?.parentElement?.querySelector<HTMLElement>(
      run ? '.sitename[data-action]' : '.hand .face',
    ))}>
    <Glyph name={run ? 'up' : 'down'} />{run ? 'Servers' : 'Hand'}
  </button>
}

// Short landscape viewports show only part of the mat at once. These
// shortcuts move the viewport without selecting a card or changing priority.
export function BoardJumps({ side, close }: { side: Side; close?: () => void }) {
  const servers = ['Servers', '.serverrow'], rig = ['Rig', '.rig']
  const zones = side === 'corp' ? [rig, servers] : [servers, rig]
  zones.push([side === 'corp' ? 'HQ' : 'Grip', '.hand, .discardHand'])
  return (
    <div className="boardJumps" role="group" aria-label="Jump to board area">
      {zones.map(([name, selector]) => (
        <button key={name} aria-label={'Show ' + name} onClick={() => {
          const area = document.querySelector<HTMLElement>('.arena')?.querySelector(selector)
          close?.()
          requestAnimationFrame(() => area?.scrollIntoView({ block: 'center', inline: 'nearest' }))
        }}>{name}</button>
      ))}
    </div>
  )
}
