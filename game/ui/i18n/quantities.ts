import { symbolWords, type GameSymbol } from '../symbols.ts'
import type { Message } from '../../engine/messages.ts'
import { catalogKey, type Locale, type Translate } from './messages.ts'

const plurals = { card: 'cards', deck: 'decks', issue: 'issues', identity: 'identities', choice: 'choices' } as const
type Unit = keyof typeof plurals

// Standalone counts in lists and filters. A noun in a sentence may need
// a different case, so translate those sentences with their own slots.
const few = {
  pl: { deck: 'talie', issue: 'problemy', identity: 'tożsamości', choice: 'opcje' },
  ru: { deck: 'колоды', issue: 'ошибки', identity: 'роли', choice: 'варианта' },
}
const counters = {
  ja: { card: '枚', deck: 'デッキ', issue: '件の問題', identity: '枚のID', choice: '通りの選択肢' },
  'zh-Hans': { card: '张牌', deck: '副牌组', issue: '个问题', identity: '张特性牌', choice: '个选项' },
  'zh-Hant': { card: '張牌', deck: '副牌組', issue: '個問題', identity: '張身分牌', choice: '個選項' },
}

// Standalone game amounts, shared by message slots and spoken symbols.
// Each row gives the one, few and many forms for integer counts.
const amounts = {
  pl: {
    repeat: ['powtórzenie', 'powtórzenia', 'powtórzeń'],
    card: ['karta', 'karty', 'kart'],
    credit: ['kredyt', 'kredyty', 'kredytów'],
    'stealth credit': ['kredyt z niewykrywalnej karty', 'kredyty z niewykrywalnych kart', 'kredytów z niewykrywalnych kart'],
    'recurring credit': ['odnawialny kredyt', 'odnawialne kredyty', 'odnawialnych kredytów'],
    click: ['klik', 'kliki', 'klików'],
    'memory unit': ['jednostka pamięci', 'jednostki pamięci', 'jednostek pamięci'],
    tag: ['znacznik namiaru', 'znaczniki namiaru', 'znaczników namiaru'],
    point: ['punkt', 'punkty', 'punktów'],
    'agenda point': ['punkt projektu', 'punkty projektu', 'punktów projektu'],
    counter: ['znacznik', 'znaczniki', 'znaczników'],
    'agenda counter': ['znacznik projektu', 'znaczniki projektu', 'znaczników projektu'],
    'advancement counter': ['znacznik rozwoju', 'znaczniki rozwoju', 'znaczników rozwoju'],
    'power counter': ['znacznik reakcji', 'znaczniki reakcji', 'znaczników reakcji'],
    'virus counter': ['znacznik wirusów', 'znaczniki wirusów', 'znaczników wirusów'],
    'bad publicity counter': ['znacznik złej prasy', 'znaczniki złej prasy', 'znaczników złej prasy'],
  },
  ru: {
    repeat: ['повтор', 'повтора', 'повторов'],
    card: ['карта', 'карты', 'карт'],
    credit: ['кредит', 'кредита', 'кредитов'],
    'stealth credit': ['скрытый кредит', 'скрытых кредита', 'скрытых кредитов'],
    'recurring credit': ['возобновляемый кредит', 'возобновляемых кредита', 'возобновляемых кредитов'],
    click: ['клик', 'клика', 'кликов'],
    'memory unit': ['единица памяти', 'единицы памяти', 'единиц памяти'],
    tag: ['метка', 'метки', 'меток'],
    point: ['очко', 'очка', 'очков'],
    'agenda point': ['очко проекта', 'очка проекта', 'очков проекта'],
    counter: ['жетон', 'жетона', 'жетонов'],
    'agenda counter': ['жетон проекта', 'жетона проекта', 'жетонов проекта'],
    'advancement counter': ['жетон продвижения', 'жетона продвижения', 'жетонов продвижения'],
    'power counter': ['жетон энергии', 'жетона энергии', 'жетонов энергии'],
    'virus counter': ['жетон вируса', 'жетона вируса', 'жетонов вируса'],
    'bad publicity counter': ['жетон дурной славы', 'жетона дурной славы', 'жетонов дурной славы'],
  },
} as const
type Amount = keyof typeof amounts.pl

// Preserve the English keys used by recordings. Only these exact amount
// templates select grammar from a numeric slot. Never parse rendered text.
type AmountUnit = Amount | 'bad publicity'
const amountKeys = new Map<string, { slot: string; unit: AmountUnit }>()
for (const slot of ['n', '0']) {
  amountKeys.set('{' + slot + '} bad publicity', { slot, unit: 'bad publicity' })
  for (const unit of Object.keys(amounts.pl) as Amount[]) {
    for (const word of [unit, unit + 's']) amountKeys.set('{' + slot + '} ' + word, { slot, unit })
  }
}

// Only a standalone amount with a distinct game symbol can replace its
// words. Keep qualifiers such as stealth, counter types and damage types.
const icons: Partial<Record<AmountUnit, GameSymbol['icon']>> = {
  credit: 'credits', click: 'click', tag: 'tags', point: 'points', 'agenda point': 'points',
  'bad publicity': 'badPub', 'recurring credit': 'recurringCredit', 'memory unit': 'memory',
}

export function amountSymbol({ key, args }: Message) {
  const amount = amountKeys.get(key)
  if (!amount) return
  const { unit, slot } = amount
  const icon = icons[unit]
  if (!icon) return
  const value = args?.[slot]
  if (typeof value === 'number' ? Number.isInteger(value) : typeof value === 'string' && /^[+−-]?\d+$/.test(value))
    return { icon, amount: String(value), unit, slot }
}

export function quantities(locale: Locale, t: Translate, phrase: (english: string, meaning?: string) => string) {
  const forms = new Intl.PluralRules(locale)
  function amountWord(unit: Amount, form: Intl.LDMLPluralRule) {
    if (locale === 'pl' || locale === 'ru')
      return amounts[locale][unit][form === 'one' ? 0 : form === 'few' ? 1 : 2]
  }
  function quantityTemplate(key: string, args?: Record<string, unknown>) {
    if (locale === 'en' || !args) return
    const amount = amountKeys.get(key)
    if (!amount || amount.unit === 'bad publicity') return
    const { slot, unit } = amount
    const n = args[slot]
    if (typeof n !== 'number' || !Number.isInteger(n)) return
    const form = forms.select(n)
    const word = amountWord(unit, form)
    if (word) return '{' + slot + '} ' + word
    // For example, French uses the singular for zero. Keep the original
    // pack template if there is no corresponding singular or plural.
    const variant = '{' + slot + '} ' + unit + (form === 'one' ? '' : 's')
    if (key !== variant) {
      const template = t(catalogKey(variant))
      if (template !== variant) return template
    }
  }
  function symbol(part: GameSymbol) {
    const { count, unit } = part
    if (count && Object.hasOwn(amounts.pl, unit)) {
      const form = forms.select(Number(count.replace('−', '-')))
      const word = amountWord(unit as Amount, form)
      if (word) return count + ' ' + word
      if (form === 'one') return symbolWords({ ...part, label: unit }, phrase)
    }
    return symbolWords(part, phrase)
  }
  function quantity(n: number, unit: Unit | 'click') {
    if (unit === 'click') return t(n === 1 ? '{n} click' : '{n} clicks', { n })
    if (locale === 'ko') {
      if (unit === 'card') return n + '장'
      if (unit === 'issue') return '문제 ' + n + '개'
      return t(unit) + ' ' + n + (unit === 'identity' ? '장' : '개')
    }
    if (locale === 'ja' || locale === 'zh-Hans' || locale === 'zh-Hant')
      return n + counters[locale][unit]
    const form = forms.select(n)
    if (locale === 'pl' || locale === 'ru') {
      if (unit === 'card') return n + ' ' + amountWord(unit, form)
      if (form === 'few') return n + ' ' + few[locale][unit]
      if (form === 'many' && unit === 'choice') return n + (locale === 'pl' ? ' opcji' : ' вариантов')
    }
    const name = t(form === 'one' ? unit : plurals[unit])
    return n + ' ' + (unit === 'identity' && locale !== 'de' ? name.toLocaleLowerCase(locale) : name)
  }
  return { quantity, symbol, quantityTemplate }
}
