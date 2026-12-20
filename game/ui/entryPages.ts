import { createElement as h } from 'react'
import { guidePaths, pagePath, type Guide } from '../routes.ts'
import { LoadingBar, OpeningRetry } from './LoadingBar.ts'
import { WordmarkArt } from './wordmark.ts'
import type { Translate } from './i18n/messages.ts'

// The Node build renders these same components into the public HTML. No
// session, language download or lobby connection is required to follow a link.
export function Connecting({ t, online, loading }: { t: Translate; online?: boolean; loading?: boolean }) {
  const [before, learn, first, practice, second, multiplayer, after] =
    t('*Learn both sides in nine guided lessons*, *practice against the AI*, or *play a friend*. Play solo for free without an account.').split('*')
  return h('div', { className: 'homeLoading' },
    h('span', { role: 'status', 'data-nosnippet': true }, h(LoadingBar), t(loading ? 'Loading…' : online ? 'Loading your games…' : 'Connecting…')),
    h('h1', null, t('Play Netrunner online')),
    h('p', null, before,
      h('a', { href: guidePaths.learn }, learn), first,
      h('a', { href: guidePaths.skirmish }, practice), second,
      h('a', { href: guidePaths.multiplayer }, multiplayer), after))
}

export function Opening({ t, boot, loading }: { t: Translate; boot?: boolean; loading?: boolean }) {
  return h('div', { className: boot ? 'openingHome' : 'screen homePage' },
    h('nav', null, h('span', { className: 'entryLogo' }, h(WordmarkArt))),
    h('main', { className: 'home' },
      h('section', { className: 'homeFocus' }, h(Connecting, { t, loading: boot || loading })),
      loading && h(OpeningRetry, { t })),
    boot && h(OpeningRetry, { t }))
}

export const guideCopy = {
  learn: {
    title: 'Learn to play Netrunner',
    description: 'Steal agendas as the Runner and defend them as the Corp. Nine guided lessons teach both sides.',
    action: 'Open lessons', href: '/#learn',
  },
  skirmish: {
    title: 'Play Netrunner against AI',
    description: 'Choose your deck, side and difficulty to play against the AI.',
    action: 'Set up a skirmish', href: pagePath({ page: 'practice' }),
  },
  multiplayer: {
    title: 'Play Netrunner with friends',
    description: 'Sign in to host a table, join a friend or watch a live game.',
    action: 'Open multiplayer', href: pagePath({ page: 'lobby' }),
  },
} as const

export function PlayGuide({ guide, t }: { guide: Guide; t: Translate }) {
  const copy = guideCopy[guide]
  return h('main', { className: 'playGuide', 'data-guide': guide },
    h('a', { href: '/', className: 'entryLogo', 'aria-label': t('Trace Seven home') }, h(WordmarkArt)),
    h('section', null,
      h('h1', null, t(copy.title)),
      h('p', null, t(copy.description)),
      h('a', { href: copy.href, className: 'guideAction' }, t(copy.action))))
}
