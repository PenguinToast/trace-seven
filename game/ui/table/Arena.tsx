import { useMemo, type CSSProperties } from 'react'
import { bonusTargets } from './raidGoals.ts'
import { Glyph } from '../icons.tsx'
import { Icon, richText, text } from '../shared.tsx'
import { board, iceDropHosts, playDrop } from './board.ts'
import { useCardDrag } from './useCardDrag.ts'
import { centrals, drawOrder, serverOrder, here, priceLabel } from './presentation.ts'
import { TurnRibbon } from './TurnRibbon.tsx'
import { BoardCard } from './BoardCard.tsx'
import type { BoardControls } from './useTableControls.ts'
import { installIntent } from './installIntent.ts'
import { DiscardHand } from './DiscardHand.tsx'
import { RunTracer } from './RunTracer.tsx'
import { ServerMark } from './ServerMark.tsx'
import { useServerMotion } from './serverMotion.ts'
import { ServerTabs } from './ServerTabs.tsx'
import './installActions.css'
import './rootStack.css'

function Servers({ controls, intro }: Pick<Props, 'controls' | 'intro'>) {
  useServerMotion(controls)
  const {
    v, menu, siteRow, preview, drag, guide, guidedPile, zone,
    control, pressed, inspect, playAt,
  } = controls
  const side = v.side
  const play = playDrop(v, controls.actions, drag)
  const hosts = iceDropHosts(play, controls.taught)
  const sites = useMemo(() => serverOrder(intro
    ? v.servers.filter(site => intro.includes(site.id)) : v.servers, side), [intro, v.servers, side])
  const goals = v.heist?.systems && v.actions.some(a => a.mode === 'push')
    ? bonusTargets(v.heist) : v.heist?.targets
  const newRemote = menu.targets.get('new')
  const newPrice = newRemote && priceLabel(newRemote)
  const layout = {
    '--count': sites.length,
    '--layers': Math.max(0, ...sites.map((s) => s.ice.length)),
  } as CSSProperties
  return (
    <div className="serverrow" ref={siteRow}>
      {side === 'corp' && drag && <PlayTarget controls={controls} />}
      <div
        className="sites"
        style={layout}
        // A parked cursor or touch-generated :hover must yield to Tab and taps.
        onPointerMove={e => {
          if (e.pointerType === 'mouse' && e.currentTarget.dataset.lift !== 'hover')
            e.currentTarget.dataset.lift = 'hover'
        }}
        onPointerDown={e => { if (e.pointerType !== 'mouse') delete e.currentTarget.dataset.lift }}
        onFocus={e => { if (e.target.matches(':focus-visible')) e.currentTarget.dataset.lift = 'focus' }}
      >
        {sites.map((s) => {
          const missionTarget = v.mission?.targets.includes(s.id) || goals?.includes(s.id)
          const dest = menu.targets.get(s.id)
          const install = installIntent(v, dest)
          const installHint = install?.hint
          const runHint = dest?.runTargets ? 'Run ' + s.label + ' · ' + text(dest.label)
            : dest?.pickPurpose === 'run' ? 'Run ' + s.label : undefined
          const destination = dest && { action: dest, site: s.id, runHint }
          const archives = s.id === 'archives'
          const available = archives && !dest && menu.piles.corp.size > 0
          const central = centrals[s.id]
          const publicZone = s.id === 'hq' ? v.corp.hand : archives ? v.corp.discard : undefined
          const count = s.id === 'rd' ? v.corp.deck : (publicZone ?? s.root).length
          const contents = (central?.zone ?? 'Root') + ' · ' + count + (count === 1 ? ' card' : ' cards')
          // Ice is stored from the root out. At the Corp seat the Runner
          // enters from above, so the outermost ice is first on screen.
          const ice = side === 'corp' ? s.ice.slice().reverse() : s.ice
          const progress = v.run?.server === s.id && v.run.phase !== 'run-end' ? v.run.traversal : undefined
          function iceState(i: number) {
            if (!progress) return
            const depth = side === 'corp' ? ice.length - i : i + 1
            if (depth === progress.iceAhead) return 'current'
            if (depth > progress.iceAhead) return 'behind'
          }
          const showDeck = s.id === 'rd' && (side === 'corp' || !!v.corp.deckOrder)
          const inspectSite = () => {
            if (showDeck) return v.corp.deckOrder ? inspect(drawOrder('R&D', v.corp.deckOrder)) : controls.open('rd')
            inspect({
              title: s.label,
              faces: [...s.root, ...s.ice, ...(publicZone || [])],
              discard: archives ? 'corp' : undefined,
            })
          }
          const armed = dest && dest.kind !== 'run'
          return (
            <section
              key={s.id}
              data-site={s.id}
              data-drop={drag && drag === dest?.card ? dest.key : undefined}
              data-central={central ? s.id : undefined}
              data-server-install={dest?.serverInstall?.zone}
              data-objective={missionTarget || undefined}
              className={
                'site ' +
                (v.run?.server === s.id ? 'invasion ' : '') +
                (dest ? 'reachable ' : '') +
                (available ? 'pileReady ' : '') +
                (armed ? 'target ' : '') +
                (guide?.server === s.id ? 'aimed' : '')
              }
              {...preview.link(dest && s.id)}
              onClick={(e) => {
                e.stopPropagation()
                if (e.detail > 1) return
                if (dest && !e.shiftKey) playAt(dest, s.id)
                else inspectSite()
              }}
            >
              {s.marked && <ServerMark />}
              <button
                className="bare sitename"
                {...control(dest)}
                data-discard={archives && !dest ? 'corp' : undefined}
                aria-haspopup={!dest || install?.dialog ? 'dialog' : undefined}
                {...here(guide?.server === s.id || (!zone && available && guidedPile === 'corp'))}
                aria-label={
                  dest
                    ? runHint ?? (dest.kind === 'choice' ? 'Select ' : '') + text(dest.label)
                    : available
                    ? 'Open Archives, ' + menu.piles.corp.size + ' available'
                    : 'Inspect ' + s.label
                }
                aria-description={[installHint, contents, s.ice.length + ' ice', s.marked && 'Runner mark', missionTarget && 'Part of your goal'].filter(Boolean).join(' · ')}
              >
                <span>{s.label}</span>
                <small title={showDeck && !dest ? 'Inspect cards left in R&D' : contents}>{count}</small>
              </button>
              <div className={s.root.length > 1 ? 'roots rootStack' : 'roots'}>
                {s.root.length ? (
                  s.root.map((f) => <BoardCard key={f.uid} face={f} controls={controls} destination={destination} />)
                ) : (
                  <div aria-hidden="true" className="node">
                    <span>
                      <Icon name={central?.icon ?? 'lobby'} />
                    </span>
                    <small>{central?.zone ?? 'Empty'}</small>
                  </div>
                )}
              </div>
              <span className="serverDivider" aria-hidden="true" />
              <div className={ice.length > 1 ? 'icebank iceStack' : 'icebank'}>
                {ice.length ? (
                  ice.map((f, i) => {
                    const host = hosts?.includes(f.uid)
                    return <div key={f.uid} data-run-ice={iceState(i)}
                      data-ice-host={host ? f.uid : undefined} data-drop={host ? play?.key : undefined}>
                      <BoardCard face={f} controls={controls} destination={destination} />
                    </div>
                  })
                ) : (
                  <small><Glyph name="outlineDiamond" /> No ice</small>
                )}
              </div>
              {progress && <RunTracer progress={progress} count={ice.length} fromTop={side === 'corp'} />}
              <ServerTabs controls={controls} name={s.label} dest={dest} install={install}
                pile={available} running={!!progress} />
              <span className="siteFrame" aria-hidden="true" />
              {central && <span className="siteRim" aria-hidden="true" />}
            </section>
          )
        })}
        {newRemote && (
          <button
            className="site target addSite"
            data-site="new"
            {...control(newRemote)}
            aria-label={text(newRemote.label)}
            {...here(guide?.server === 'new')}
            {...preview.link('new')}
            onClick={() => pressed(newRemote.key)}
            data-drop={drag && drag === newRemote.card ? newRemote.key : undefined}
          >
            <strong><Glyph name="plus" /></strong> New remote
            {newPrice && <span className="siteEdge" aria-hidden="true">
              <span className="siteVerb">Install · {newPrice}</span>
            </span>}
          </button>
        )}
      </div>
    </div>
  )
}

type Props = { intro?: readonly string[]; controls: BoardControls; covered: boolean; stage: string }

function PlayTarget({ controls: { v, actions, drag } }: Pick<Props, 'controls'>) {
  const a = playDrop(v, actions, drag)
  if (!a) return null
  return <span className="playDrop" data-drop={a.key}>
    <span>{richText(a.label)}{a.iceHosts?.length ? ' · Choose ice' : ''}</span>
  </span>
}

export function Arena({ controls: live, intro, covered, stage }: Props) {
  const { v, drag, actions, taught } = live
  // Only the mat previews a drag. Opening the card panel mid-gesture
  // would resize the mat and move the destination under the finger.
  const selection = useMemo(() => {
    if (!drag) return
    const chosen = v[v.side].hand.find(f => f.uid === drag) ?? v.rig.find(f => f.uid === drag)
    if (chosen) return { chosen, menu: board(v, actions, chosen, !!taught) }
  }, [v, drag, actions, taught])
  const controls = selection ? { ...live, ...selection } : live
  const dragControls = useCardDrag(controls)
  const side = v.side
  const our = v[side]
  const corp = <Servers controls={controls} intro={intro} />
  const rig = (!intro || v.rig.length > 0 || (side === 'runner' && drag)) && (
    <div className="rig">
      {side === 'runner' && drag && <PlayTarget controls={controls} />}
      {v.rig.length ? (
        <div>{v.rig.map((f) => <BoardCard key={f.uid} face={f} controls={controls} owner="runner" />)}</div>
      ) : (
        <small>—　Runner rig　—</small>
      )}
    </div>
  )
  return (
    <main className="arena" inert={covered} {...dragControls}>
      {side === 'runner' ? corp : rig}
      <TurnRibbon controls={controls} stage={stage} handOnly={!!intro && !intro.includes('hq')} />
      {side === 'runner' ? rig : corp}
      {controls.discard ? <DiscardHand key={controls.decisionId} controls={controls} /> : <div className="hand">
        <div>{our.hand.map((c, i) => <BoardCard key={c.uid} face={c} handIndex={i} controls={controls} owner={side} />)}</div>
      </div>}
    </main>
  )
}
