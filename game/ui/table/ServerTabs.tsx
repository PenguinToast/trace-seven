import { msg, serverName, type Message } from '../../engine/messages.ts'
import type { Translate } from '../i18n/messages.ts'
import { useLanguage } from '../i18n/language.tsx'
import type { Action, Face, View } from '../../types.ts'
import { cardLabel } from '../cards/names.ts'
import { Glyph } from '../icons.tsx'
import { ActionReason, ActionTip, type ActionHelp } from './ActionReason.tsx'
import { installFollowup, runDestination } from './board.ts'
import type { installIntent } from './installIntent.ts'
import { here, priceLabel } from './presentation.ts'
import { DisabledButton } from '../DisabledButton.tsx'
import type { BoardControls } from './useTableControls.ts'
import './serverTabs.css'

export function destinationLabel(a: Action, t: Translate, compact?: boolean) {
  const run = runDestination(a)
  const verb = run ? 'Run'
    : a.replaces?.length ? 'Replace'
    : a.kind === 'play' || a.installCost != null ? 'Install'
    : 'Select'
  // A free install fits on one line even in the narrowest ice lane.
  const freeInstall = compact && verb === 'Install' && (a.installCost ?? a.creditCost) === 0
  const price = freeInstall ? '' : priceLabel(a)
  const count = run && a.clickCost && (a.kind === 'run' || a.clickCost > 1) ? a.clickCost : undefined
  const clicks = count && <>{count}<Glyph name="click" /></>
  // A translator can reparent the price, separator or even a single space.
  // Replace the caption as a unit when its terms change. The surrounding
  // button keeps its focus when a player cancels a run event.
  const explained = run && !!a.costExplanation
  const caption = [verb, price, count, explained].join('/')
  if (explained) return <span key={caption}>
    {t(verb)}{(price || clicks) && <> <span className="sitePrice">{price}{price && clicks && ' '}{clicks}</span></>}
  </span>
  return <span key={caption}>
    {run && <><Glyph name="up" /> </>}{t(verb)}
    {price && ' · ' + price}
    {clicks && <> · {clicks}</>}
  </span>
}

type Status = { role?: 'breach' | 'success'; label: Message }

export function serverStatus(run: View['run'], id: string): Status | undefined {
  if (!run?.traversal || run.phase === 'run-end') return
  const { replacement } = run
  if (replacement?.target === id) {
    const count = replacement.total ?? 0
    return { role: 'breach', label: count > 1 ? msg('Breach ×{0}', count) : msg('Breach') }
  }
  if (run.server !== id) return
  return replacement ? { role: 'success', label: msg('Success') } : { label: msg('Running') }
}

type Props = {
  controls: BoardControls
  name: string
  run?: { label: string; confirm: boolean; guided: boolean }
  dest?: Action
  help?: ActionHelp
  prohibited?: Message
  install: ReturnType<typeof installIntent>
  replaceHost?: Face
  pile: boolean
  status?: Status
  compact?: boolean
}

// The section handles primary clicks and drops. Its name button provides
// non-run actions to keyboard users. During runs the title opens the
// inspector and the tab owns the shortcut. Tooltip taps never select the site.
export function ServerTabs({ controls, name, dest, run, install, replaceHost, pile, status, compact, help, prohibited }: Props) {
  const { t, translate, title } = useLanguage()
  const { chooseInstall, choosingArchives, v } = controls
  if (dest && install) {
    const manage = install.manageMessage && translate(install.manageMessage)
    const secondary = install.secondaryMessage && translate(install.secondaryMessage)
    const shortInstall = compact && !dest.serverInstall && dest.installCost === 0
    return <div className="siteEdge installActions" title={translate(install.hintMessage)}>
      <span className="siteVerb" aria-hidden="true" key={replaceHost ? 'replace' : 'install'}>{replaceHost
        ? <>{t('Replace…')}<span className="replaceHost">{cardLabel(title(replaceHost))}</span></>
        : shortInstall ? t('Install') : translate(install.labelMessage)}</span>
      {secondary && (
        <button
          className="manageInstall"
          aria-label={secondary + ' · ' + translate(serverName(name))}
          aria-description={manage}
          title={manage}
          data-drop={controls.drag && controls.drag === dest.card ? dest.key : undefined}
          aria-haspopup="dialog"
          onClick={e => {
            e.stopPropagation()
            if (e.detail <= 1 || installFollowup(e.detail, dest, controls.chosen)) chooseInstall(dest)
          }}
        >{compact ? t('Trash installed…') : secondary}</button>
      )}
    </div>
  }
  if (prohibited) return <div className="siteEdge" onClick={e => e.stopPropagation()}>
    <DisabledButton className="siteVerb" label={translate(msg('Run {0}', serverName(name)))}
      reason={<ActionReason reason={prohibited} />}>
      <span><Glyph name="up" /> {t('Run')}</span>
    </DisabledButton>
  </div>
  if (dest && run) return <div className="siteEdge">
    <span className={'siteVerb' + (help ? ' siteWithTip' : '')}>
      <button className="bare siteRun" {...controls.control(dest)} {...here(run.guided)}
        aria-label={run.label} aria-description={help?.description} aria-haspopup={run.confirm ? 'dialog' : undefined}>
        {help?.warning ? t('Run') : destinationLabel(dest, t, compact)}
      </button>
      {help && <span onClick={e => e.stopPropagation()}><ActionTip help={help} /></span>}
    </span>
  </div>
  if (!dest && !pile && !status) return null
  // A decision on the attacked server takes precedence over its status.
  // Replace only the caption when its structure changes. A translator may
  // have moved the words or spaces between the old caption's icons.
  return <div className="siteEdge" aria-hidden="true">
    {dest ? <span className="siteVerb" key="destination">{destinationLabel(dest, t, compact)}</span>
      : pile ? <span className="siteVerb discardCue" key="pile">
          {choosingArchives ? t('Choosing') : (
            <span>{v.phase === 'choice' ? t('Choose') : t('Plays')} <Glyph name="launch" /></span>
          )}
        </span>
      : <span className="siteVerb runningTab" key={status?.role ?? 'running'}>
          <span>{status?.role === 'success' && <Glyph name="check" />}{status && translate(status.label)}</span>
        </span>}
  </div>
}
