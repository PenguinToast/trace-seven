// Both directions project only named fields. Commands and tagged variants
// require an exact match. State records can also carry fields from a newer writer.
export type Codec<Wire> = {
  write(value: any): Wire
  read(value: unknown): any
}
export type Wire<C> = C extends Codec<infer T> ? T : never
type Fields = Record<string, Codec<unknown>>
type Row<F extends Fields> = { [K in keyof F]: Wire<F[K]> }
export type Data = Record<string, any>

export function expect(test: unknown, field: string): asserts test {
  if (!test) throw Error('Invalid saved ' + field)
}
export function record(value: unknown): asserts value is Data {
  expect(value && typeof value === 'object' && !Array.isArray(value), 'record')
}
export function single<T>(check: (v: unknown) => v is T, field: string): Codec<T> {
  function validate(v: unknown) {
    expect(check(v), field)
    return v
  }
  return { read: validate, write: validate }
}
export const string = single((v): v is string => typeof v === 'string', 'text')
export const bool = single((v): v is boolean => typeof v === 'boolean', 'flag')
export const integer = single((v): v is number => Number.isSafeInteger(v), 'integer')
export const count = single((v): v is number => Number.isSafeInteger(v) && Number(v) >= 0, 'count')
export const literal = <const T extends readonly (string | boolean | number | null)[]>(...values: T) =>
  single((v): v is T[number] => values.includes(v as T[number]), 'value for ' + values.join('/'))
export const side = literal('corp', 'runner')
export const damage = literal('net', 'meat', 'core')

export function list<T>(item: Codec<T>): Codec<T[]> {
  return {
    write(values) {
      expect(Array.isArray(values), 'list')
      return values.map(value => item.write(value))
    },
    read(values) {
      expect(Array.isArray(values), 'list')
      return values.map(value => item.read(value))
    },
  }
}

export const cardAction = shape({ kind: literal('play', 'ability', 'subroutine'), key: string, id: string, uid: string })
const viewers = { corp: count, runner: count, omni: count, spectator: count }
export const eventRef = shape(viewers, { events: shape(viewers), action: cardAction })

export function dictionary<T>(item: Codec<T>): Codec<Record<string, T>> {
  function convert(values: unknown, method: 'read' | 'write') {
    record(values)
    const result: Record<string, T> = Object.create(null)
    for (const key of Object.keys(values)) {
      expect(key !== '__proto__' && key !== 'constructor' && !key.startsWith('$'), 'dictionary key')
      if (method === 'write' && values[key] === undefined) continue
      result[key] = item[method](values[key])
    }
    return result
  }
  return { write: values => convert(values, 'write'), read: values => convert(values, 'read') }
}

// PositionLinks indexes ownership before decoding. A skipped subtree must
// never supply an anchor that a known field can refer to.
function checkSkipped(value: unknown) {
  if (!value || typeof value !== 'object') return
  expect(!Object.hasOwn(value, '$id'), 'ownership link')
  for (const child of Object.values(value)) checkSkipped(child)
}

export function stateRecord<R extends Fields, O extends Fields = {}>(required: R, optional?: O) {
  return shape(required, optional, true)
}

export function shape<R extends Fields, O extends Fields = {}>(required: R, optional?: O, extensible = false): Codec<Row<R> & Partial<Row<O>>> {
  const fields = Object.entries({ ...required, ...optional })
  function convert(input: unknown, method: 'write' | 'read') {
    record(input)
    const row: Data = {}
    if (method === 'read') {
      for (const key of Object.keys(input)) {
        if (Object.hasOwn(required, key) || (optional && Object.hasOwn(optional, key))) continue
        expect(extensible && !key.startsWith('$') && key !== '__proto__' && key !== 'constructor', 'field ' + key)
        checkSkipped(input[key])
      }
    }
    for (const [key, codec] of fields) {
      if (input[key] === undefined) {
        expect(!Object.hasOwn(required, key), 'field ' + key)
        continue
      }
      row[key] = codec[method](input[key])
    }
    return row as Row<R> & Partial<Row<O>>
  }
  return { write: v => convert(v, 'write'), read: v => convert(v, 'read') }
}

// These collections have game-defined order, e.g. simultaneous costs.
export function orderedSet<T>(item: Codec<T>): Codec<T[]> {
  const many = list(item)
  return {
    write: set => many.write(Array.from(set)),
    read(values) {
      const items = many.read(values)
      const result = new Set(items)
      expect(result.size === items.length, 'duplicate set entry')
      return result
    },
  }
}
export function byName<T>(item: Codec<T>): Codec<Record<string, T>> {
  const entries = dictionary(item)
  return {
    write: values => entries.write(Object.fromEntries(values)),
    read: values => new Map(Object.entries(entries.read(values))),
  }
}
export function component<T>(rules: Codec<T>, fresh: (data: Data) => object): Codec<T> {
  return {
    write(value) { return rules.write(value) },
    read(value) {
      const fields = rules.read(value)
      return Object.assign(fresh(fields), fields)
    },
  }
}
export const flags = dictionary(integer)
export const handle = shape({ id: string, uid: string })
export const both = <T>(item: Codec<T>) => shape({ corp: item, runner: item })

export function either<A, B>(test: (value: any) => boolean, a: Codec<A>, b: Codec<B>): Codec<A | B> {
  return {
    write: value => (test(value) ? a : b).write(value),
    read: value => (test(value) ? a : b).read(value),
  }
}
export const textOr = <T>(other: Codec<T>) => either(value => typeof value === 'string', string, other)
