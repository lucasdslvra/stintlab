import type { Analysis } from './api'

/** En dessous, la tendance dépend trop d'un seul tour. */
export const WEAR_LAPS = 8

/**
 * Temps perdu par litre à bord, à chaque tour. Assetto Corsa ne le donne pas :
 * c'est un ordre de grandeur, proportionnel à la longueur du tour.
 */
export const usualWeight = (lapMs: number) => Math.round((lapMs * 0.00024) / 5) * 5

export interface Pace {
  /** Temps au tour avec des pneus neufs et un demi-réservoir. */
  lapMs: number
  /** Temps perdu par tour de pneus. `null` si la tendance n'est pas nette. */
  wearMs: number | null
}

/** Le rythme d'un stint, une fois retirée l'essence qui s'en va. */
export function paceOf(
  { laps, fuel_start, fuel_per_lap }: Pick<Analysis, 'fuel_start' | 'fuel_per_lap'> & { laps: { number: number; time_ms: number }[] },
  tank: number,
  weightMs: number,
): Pace | null {
  const first = laps[0]
  if (!first) return null
  const points = laps.map((l) => ({
    age: l.number - 1,
    ms: l.time_ms - weightMs * (fuel_start - fuel_per_lap * (l.number - first.number + 0.5) - tank / 2),
  }))
  const n = points.length
  const mean = (of: (p: (typeof points)[number]) => number) => points.reduce((sum, p) => sum + of(p), 0) / n
  const [age, ms] = [mean((p) => p.age), mean((p) => p.ms)]
  const flat = { lapMs: ms, wearMs: null }
  if (n < WEAR_LAPS) return flat
  const spread = points.reduce((sum, p) => sum + (p.age - age) ** 2, 0)
  const slope = points.reduce((sum, p) => sum + (p.age - age) * (p.ms - ms), 0) / spread
  const noise = points.reduce((sum, p) => sum + (p.ms - ms - slope * (p.age - age)) ** 2, 0) / (n - 2)
  // Deux fois et demie l'erreur : une tendance due au hasard est alors rare.
  if (slope <= 0 || slope < 2.5 * Math.sqrt(noise / spread)) return flat
  return { lapMs: ms - slope * age, wearMs: slope }
}
