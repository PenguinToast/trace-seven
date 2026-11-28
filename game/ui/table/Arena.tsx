import { useMemo, type CSSProperties } from 'react'
import { Glyph } from '../icons.tsx'
import { Icon, Mark, text } from '../shared.tsx'
import { capitalize, centrals, serverOrder, here, priceLabel } from './presentation.ts'
import { keywordText } from './keywordText.tsx'
import { BoardCard } from './BoardCard.tsx'
import type { BoardControls } from './useTableControls.ts'
import { installIntent } from './InstallPreference.tsx'
import { DiscardHand } from './DiscardHand.tsx'
import { RunTracer } from './RunTracer.tsx'
import { ServerMark } from './ServerMark.tsx'
import { useServerMotion } from './serverMotion.ts'
import { ServerTabs } from './ServerTabs.tsx'
import './installActions.css'
import './rootStack.css'

function Servers({ controls }: Pick<Props, 'controls'>) {
  useServerMotion(controls)
  const {
    v, menu, siteRow, target, drag, guide, guidedPile, zone,
    control, pressed, inspect, setTarget, setDrag,
  } = controls
  const side = v.side
  const sites = useMemo(() => serverOrder(v.servers, side), [v.servers, side])
  const newRemote = menu.targets.get('new')
  const newPrice = newRemote && priceLabel(newRemote)
  const layout = {
    '--count': sites.length,
    '--layers': Math.max(...sites.map((s) => s.ice.length)),
  } as CSSProperties
  return (
    <div className="serverrow" ref={siteRow}>
      <span hidden data-corp-back><Mark /></span>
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
          const missionTarget = v.mission?.targets.includes(s.id)
          const dest = menu.targets.get(s.id)
          const install = installIntent(v, dest)
          const installHint = install?.hint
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
          const showDeck = s.id === 'rd' && side === 'corp' && !v.corp.deckOrder
          const inspectSite = () => {
            if (showDeck) return controls.open('rd')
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
              data-central={central ? s.id : undefined}
              data-server-install={dest?.serverInstall?.zone}
              data-objective={missionTarget || undefined}
              className={
                'site ' +
                (v.run?.server === s.id ? 'invasion ' : '') +
                (dest ? 'reachable ' : '') +
                (available ? 'pileReady ' : '') +
                (armed ? 'target ' : '') +
                (target === s.id || guide?.server === s.id ? 'aimed' : '')
              }
              onPointerEnter={() => {
                if (dest) setTarget(s.id)
              }}
              onPointerLeave={() => setTarget('')}
              onFocus={() => {
                if (dest) setTarget(s.id)
              }}
              onBlur={() => setTarget('')}
              onDragOver={(e) => {
                if (drag && drag === dest?.card) {
                  e.preventDefault()
                  setTarget(s.id)
                }
              }}
              onDrop={(e) => {
                if (drag && drag === dest?.card) {
                  e.preventDefault()
                  setDrag('')
                  pressed(dest.key)
                }
              }}
              onClick={(e) => {
                e.stopPropagation()
                if (e.detail > 1) return
                if (dest && !e.shiftKey) pressed(dest.key)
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
                    ? (dest.kind === 'choice' ? 'Select ' : '') + text(dest.label)
                    : available
                    ? 'Open Archives, ' + menu.piles.corp.size + ' available'
                    : 'Inspect ' + s.label
                }
                aria-description={[installHint, contents, s.ice.length + ' ice', s.marked && 'Runner mark', missionTarget && 'Mission objective'].filter(Boolean).join(' · ')}
              >
                <span>{s.label}</span>
                <small title={showDeck && !dest ? 'Inspect cards left in R&D' : contents}>{count}</small>
              </button>
              <div className={s.root.length > 1 ? 'roots rootStack' : 'roots'}>
                {s.root.length ? (
                  s.root.map((f) => <BoardCard key={f.uid} face={f} controls={controls} destination={dest} destinationHint={installHint} />)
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
                  ice.map((f, i) => (
                    <div key={f.uid} data-run-ice={iceState(i)}>
                      <BoardCard face={f} controls={controls} destination={dest} destinationHint={installHint} />
                    </div>
                  ))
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
            className={'site target addSite ' + (target === 'new' ? 'aimed' : '')}
            data-site="new"
            {...control(newRemote)}
            aria-label={text(newRemote.label)}
            {...here(guide?.server === 'new')}
            onPointerEnter={() => setTarget('new')}
            onPointerLeave={() => setTarget('')}
            onClick={() => pressed(newRemote.key)}
            onDragOver={(e) => {
              if (drag && drag === newRemote.card) {
                e.preventDefault()
                setTarget('new')
              }
            }}
            onDrop={(e) => {
              if (drag && drag === newRemote.card) {
                e.preventDefault()
                setDrag('')
                pressed(newRemote.key)
              }
            }}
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

type Props = { controls: BoardControls; covered: boolean; stage: string }

export function Arena({ controls, covered, stage }: Props) {
  const { v, drag, actions, setDrag, pressed } = controls
  const side = v.side
  const our = v[side]
  const turn = v.phase === 'mulligan' ? 'Opening hands' : capitalize(v.active) + ' turn'
  const showStage = !['action', 'choice', 'mulligan'].includes(v.phase)
  const corp = <Servers controls={controls} />
  const rig = (
    <div
      className={drag && side === 'runner' ? 'rig drops' : 'rig'}
      onDragOver={(e) => {
        if (drag && side === 'runner') e.preventDefault()
      }}
      onDrop={(e) => {
        e.preventDefault()
        const options = v.actions.filter((a) => a.card === drag && a.kind === 'play' && !a.server)
        setDrag('')
        if (options.length === 1 && actions.includes(options[0]) && side === 'runner') pressed(options[0].key)
      }}
    >
      {v.rig.length ? (
        <div>{v.rig.map((f) => <BoardCard key={f.uid} face={f} controls={controls} />)}</div>
      ) : (
        <small>—　Runner rig　—</small>
      )}
    </div>
  )
  return (
    <main className="arena" inert={covered}>
      {side === 'runner' ? corp : rig}
      <div className={'divider ' + v.active}>
        <span className="turnRail" aria-hidden />
        <small className={v.run ? 'runphase' : ''}>
          {v.run
            ? <>{v.run.traversal !== null && <><Glyph name="bolt" /> Run　/　</>}{keywordText(stage)}</>
            : <span className="turnTitle">{turn + (showStage ? '　/　' + stage : '')}</span>}
        </small>
        <span className="turnRail" aria-hidden />
      </div>
      {side === 'runner' ? rig : corp}
      {controls.discard ? <DiscardHand key={controls.decisionId} controls={controls} /> : <div className="hand">
        <div>{our.hand.map((c, i) => <BoardCard key={c.uid} face={c} handIndex={i} controls={controls} />)}</div>
      </div>}
    </main>
  )
}
