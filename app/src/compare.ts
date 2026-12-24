import type { Analysis } from './api'
import { MIN_LAPS } from './trials'
import { gripKnown, weatherGaps } from './weather'

/** En dessous, un écart de chrono ne veut rien dire. */
const MIN_GAIN_MS = 50

export interface Summary {
  best: number
  mean: number
  spread: number
  top: number
}

const mean = (values: number[]) => values.reduce((a, b) => a + b, 0) / Math.max(1, values.length)

export function summary({ laps }: Analysis): Summary {
  const times = laps.map((l) => l.time_ms)
  return {
    best: Math.min(...times),
    mean: mean(times),
    spread: Math.max(...times) - Math.min(...times),
    top: Math.max(...laps.flatMap((l) => l.speed)),
  }
}

function variance(values: number[]): number {
  const m = mean(values)
  return values.reduce((sum, v) => sum + (v - m) ** 2, 0) / Math.max(1, values.length - 1)
}

/**
 * Temps gagné par tour en moyenne, en ms. `clear` est faux quand l'écart se
 * noie dans les variations d'un tour à l'autre.
 */
export function gain(before: Analysis, after: Analysis): { ms: number; clear: boolean } {
  const [b, a] = [before, after].map((x) => x.laps.map((l) => l.time_ms)) as [number[], number[]]
  const ms = mean(b) - mean(a)
  const noise = Math.sqrt(variance(b) / b.length + variance(a) / a.length)
  return { ms, clear: Math.min(a.length, b.length) >= MIN_LAPS && Math.abs(ms) >= Math.max(MIN_GAIN_MS, 2 * noise) }
}

/** Temps gagné en moyenne dans chaque virage, en ms. */
export function cornerGains(before: Analysis, after: Analysis): number[] {
  return after.corners.map((c, i) => {
    const old = before.corners[i]
    return old ? mean(old.passes.map((p) => p.time_ms)) - mean(c.passes.map((p) => p.time_ms)) : 0
  })
}

/** Ce qui peut fausser la comparaison, en plus du setup. */
export function doubts(before: Analysis, after: Analysis, changes: number | null): string[] {
  const out: string[] = []
  if (Math.min(before.laps.length, after.laps.length) < MIN_LAPS)
    out.push('Il faut au moins trois tours valides de chaque côté.')
  const gaps = weatherGaps(before, after)
  if (gaps.length > 0) out.push(`Les conditions ont trop changé : ${gaps.join(' ; ')}.`)
  else if (Math.abs(before.road_temp - after.road_temp) > 3) out.push('La température de la piste a un peu changé.')
  if (!gripKnown(before, after)) out.push('L’adhérence et le vent d’un des stints n’ont pas été enregistrés.')
  if (Math.abs(before.fuel_start - after.fuel_start) > 5) out.push('La quantité d’essence au départ est différente.')
  if (changes === null) out.push('Le setup d’un des stints est inconnu.')
  else if (changes > 2) out.push('Plus de deux réglages ont changé : impossible de savoir lequel compte.')
  return out
}
