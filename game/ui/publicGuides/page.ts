import { createElement as h } from 'react'
import { pagePath, type Guide } from '../../routes.ts'
import { WordmarkArt } from '../wordmark.ts'
import { guideCopy, labels } from './copy.ts'

const destinations = {
  learn: '/#learn',
  skirmish: pagePath({ page: 'practice' }),
  multiplayer: pagePath({ page: 'lobby' }),
}

// Render the complete guide in English. A separate script can translate
// the text in place, without an account, a socket or the game bundle.
export function PlayGuide({ guide }: { guide: Guide }) {
  const { title, intro, action, tips } = guideCopy[guide]
  for (const key of ['Trace Seven home', title, intro, action, ...tips.flat()]) {
    if (!labels[key] || labels[key].some(text => !text.trim())) throw Error('Missing guide translation: ' + key)
  }
  return h('main', { className: 'playGuide', 'data-guide': guide },
    h('a', { href: '/', className: 'entryLogo', 'aria-label': 'Trace Seven home' }, h(WordmarkArt)),
    h('div', { className: 'guideContent' },
      h('header', null,
        h('h1', null, title),
        h('p', null, intro),
        h('a', { href: destinations[guide], className: 'guideAction' }, action)),
      h('div', { className: 'guideTips' },
        tips.map(([heading, text]) => h('section', { key: heading }, h('h2', null, heading), h('p', null, text))))))
}
