import { num } from './format'

/** Le premier de chaque liste est celui du jeu, dans lequel arrivent les mesures. */
export const CHOICES = {
  pressure: ['psi', 'bar'],
  speed: ['km/h', 'mph'],
  temp: ['°C', '°F'],
} as const

type Kind = keyof typeof CHOICES
type Unit = (typeof CHOICES)[Kind][number]

const CONVERT: Record<Unit, { digits: number; from: (value: number) => number }> = {
  psi: { digits: 1, from: (v) => v },
  bar: { digits: 2, from: (v) => v * 0.0689476 },
  'km/h': { digits: 0, from: (v) => v },
  mph: { digits: 0, from: (v) => v * 0.621371 },
  '°C': { digits: 0, from: (v) => v },
  '°F': { digits: 0, from: (v) => v * 1.8 + 32 },
}

const KEY = 'units'

function read(): Record<Kind, Unit> {
  const units: Record<Kind, Unit> = { pressure: 'psi', speed: 'km/h', temp: '°C' }
  try {
    const kept = JSON.parse(localStorage.getItem(KEY) ?? '{}')
    for (const kind of Object.keys(units) as Kind[])
      if ((CHOICES[kind] as readonly string[]).includes(kept[kind])) units[kind] = kept[kind]
  } catch {
    // Rien d'enregistré, ou illisible : les unités du jeu conviennent.
  }
  return units
}

const chosen = read()

export const unit = (kind: Kind) => chosen[kind]

export function setUnit(kind: Kind, value: Unit) {
  chosen[kind] = value
  localStorage.setItem(KEY, JSON.stringify(chosen))
}

/** La valeur seule, dans l'unité choisie. */
export function inUnit(kind: Kind, value: number): string {
  const { digits, from } = CONVERT[chosen[kind]]
  return num(from(value), digits)
}

export const amount = (kind: Kind, value: number) => `${inUnit(kind, value)} ${unit(kind)}`

/** Écart entre deux températures : 10 °C d'écart font 18 °F, pas 50. */
export const tempGap = (gap: number) => `${num(chosen.temp === '°F' ? gap * 1.8 : gap)} ${chosen.temp}`
