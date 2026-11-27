import type { Side } from '../../types.ts'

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
