import type { LogPart } from '../table/logText.ts'

type Labels = {
  locale: string
  t: (key: string) => string
  title: (part: LogPart) => string
}

const verbs: Record<string, string> = {
  plays: 'Play', uses: 'Use', scores: 'Score', steals: 'Steal',
  installs: 'Install', rezzes: 'Rez', advances: 'Advance', runs: 'Run',
}

// The log parser has already identified public card and server slots.
// Leave unrecognized sentences intact, including facedown installations.
export function logCaption(parts: LogPart[], index: number, { locale, t, title }: Labels) {
  const part = parts[index]
  if (locale === 'en') return part.text
  if (part.kind === 'card' && part.id) return title(part)
  if (part.kind !== 'text') return part.text
  const action = /^(Corp|Runner) (.+)$/.exec(part.text)
  if (!action) return part.text
  const [, side, move] = action
  const prefix = t(side) + ' · '
  if (move === 'keeps their hand') return prefix + t('Keep hand')
  if (move === 'takes a mulligan') return prefix + t('Redraw hand')
  const draw = /^draws (\d+) cards?$/.exec(move)
  if (draw) return prefix + t('Draw') + ' ' + draw[1]
  const target = parts[index + 1]
  const verb = move.trimEnd()
  if ((target?.kind === 'card' || target?.kind === 'server') && Object.hasOwn(verbs, verb))
    return prefix + t(verbs[verb]) + ' '
  return part.text
}
