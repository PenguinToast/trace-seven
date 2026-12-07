import { symbolWords, type GameSymbol } from '../symbols.ts'
import type { Locale, Translate } from './messages.ts'

const plurals = { card: 'cards', deck: 'decks', issue: 'issues', identity: 'identities', choice: 'choices' }
type Unit = keyof typeof plurals

// Standalone counts in lists and filters. A noun in a sentence may need
// a different case, so translate those sentences with their own slots.
const few = {
  pl: { card: 'karty', deck: 'talie', issue: 'problemy', identity: 'tożsamości', choice: 'opcje' },
  ru: { card: 'карты', deck: 'колоды', issue: 'ошибки', identity: 'личности', choice: 'варианта' },
}
const counters = {
  ja: { card: '枚', deck: 'デッキ', issue: '件の問題', identity: '枚のID', choice: '通りの選択肢' },
  'zh-Hans': { card: '张牌', deck: '副牌组', issue: '个问题', identity: '个身份', choice: '个选项' },
  'zh-Hant': { card: '張牌', deck: '副牌組', issue: '個問題', identity: '個身分', choice: '個選項' },
}

// Polish and Russian use different noun forms after 2 and 5. These
// are spoken amounts, separate from plural glossary headings.
const amounts: Record<'pl' | 'ru', Record<string, [string, string, string]>> = {
  pl: {
    credit: ['kredyt', 'kredyty', 'kredytów'],
    'recurring credit': ['odnawialny kredyt', 'odnawialne kredyty', 'odnawialnych kredytów'],
    click: ['klik', 'kliki', 'klików'],
    'memory unit': ['jednostka pamięci', 'jednostki pamięci', 'jednostek pamięci'],
  },
  ru: {
    credit: ['кредит', 'кредита', 'кредитов'],
    'recurring credit': ['возобновляемый кредит', 'возобновляемых кредита', 'возобновляемых кредитов'],
    click: ['клик', 'клика', 'кликов'],
    'memory unit': ['единица памяти', 'единицы памяти', 'единиц памяти'],
  },
}

export function quantities(locale: Locale, t: Translate, phrase: (english: string, meaning?: string) => string) {
  const forms = new Intl.PluralRules(locale)
  function symbol(part: GameSymbol) {
    const { count, unit } = part
    if (count && (locale === 'pl' || locale === 'ru')) {
      const words = amounts[locale][unit]
      if (words) {
        const form = forms.select(Number(count.replace('−', '-')))
        return count + ' ' + words[form === 'one' ? 0 : form === 'few' ? 1 : 2]
      }
    }
    return symbolWords(part, phrase)
  }
  function quantity(n: number, unit: Unit) {
    if (locale === 'ko') {
      if (unit === 'card') return n + '장'
      if (unit === 'issue') return '문제 ' + n + '개'
      return t(unit) + ' ' + n + (unit === 'identity' ? '장' : '개')
    }
    if (locale === 'ja' || locale === 'zh-Hans' || locale === 'zh-Hant')
      return n + counters[locale][unit]
    const form = forms.select(n)
    if (locale === 'pl' || locale === 'ru') {
      if (form === 'few') return n + ' ' + few[locale][unit]
      if (form === 'many' && unit === 'choice') return n + (locale === 'pl' ? ' opcji' : ' вариантов')
    }
    const name = t(form === 'one' ? unit : plurals[unit])
    return n + ' ' + (unit === 'identity' && locale !== 'de' ? name.toLocaleLowerCase(locale) : name)
  }
  return { quantity, symbol }
}
