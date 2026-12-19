export function decision(item: unknown): import('../../engine.ts').Match
export function coverage(item: unknown): string[]
export function observe(item: unknown, ids: string[]): unknown
export function inventory(cases: unknown[]): Record<'decisions' | 'abilities' | 'mechanics', Record<string, string>>
export function rejectInvalidChildren(samples: unknown[]): string[]
export function position(game: import('../../engine.ts').Match): string
