import type { Weather } from './api'
import { num } from './format'
import { amount } from './units'

/** Écart de température qui ne change presque rien, en °C. */
export const ALIKE_C = 5
/** Un demi-point d'adhérence vaut déjà un à deux dixièmes par tour. */
const ALIKE_GRIP = 0.005
const ALIKE_WIND = 10

/** Une adhérence à 0 vient d'un stint enregistré avant que l'app la garde. */
export const gripKnown = (...list: Weather[]) => list.every((w) => w.grip > 0)

/** Ce qui sépare trop les conditions de deux stints. Vide : comparables. */
export function weatherGaps(a: Weather, b: Weather): string[] {
  const pair = (show: (w: Weather) => string) => `${show(a)}, puis ${show(b)}`
  const out: string[] = []
  if (Math.abs(a.road_temp - b.road_temp) > ALIKE_C) out.push(`piste à ${pair((w) => amount('temp', w.road_temp))}`)
  if (Math.abs(a.air_temp - b.air_temp) > ALIKE_C) out.push(`air à ${pair((w) => amount('temp', w.air_temp))}`)
  if (gripKnown(a, b)) {
    // La mémoire du jeu arrondit : on garde une petite marge.
    if (Math.abs(a.grip - b.grip) > ALIKE_GRIP + 1e-4)
      out.push(`adhérence à ${pair((w) => `${num(w.grip * 100, 1)} %`)}`)
    if (Math.abs(a.wind - b.wind) > ALIKE_WIND) out.push(`vent à ${pair((w) => amount('speed', w.wind))}`)
  }
  return out
}

export const alike = (a: Weather, b: Weather) => weatherGaps(a, b).length === 0
