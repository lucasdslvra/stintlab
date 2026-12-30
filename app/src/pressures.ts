import type { Analysis, IdealPressure, Setting } from './api'
import { MIN_LAPS } from './trials'

export const WHEELS = ['Avant gauche', 'Avant droit', 'Arrière gauche', 'Arrière droit']
/** Au-delà, d'un tour à l'autre, un pneu n'a pas fini de chauffer. En psi. */
const STEADY_PSI = 0.5

export type Unready = 'laps' | 'ideal' | 'warming'

/** Ce qui empêche de juger les pressions de ce stint, ou `null`. */
export function unready({ laps, tyres }: Analysis, ideal: IdealPressure | null): Unready | null {
  if (laps.length < MIN_LAPS) return 'laps'
  if (!ideal) return 'ideal'
  // La moyenne du stint serait loin de la pression que le pneu va atteindre.
  return tyres.some((t) => Math.abs(t.rising ?? 0) > STEADY_PSI) ? 'warming' : null
}

export const UNREADY: Record<Unready, string> = {
  laps: 'Roule au moins trois tours valides pour connaître la pression à mettre au stand.',
  ideal: 'La pression idéale de cette voiture est inconnue : impossible de dire quoi mettre au stand.',
  warming: 'La pression change encore d’un tour à l’autre. Roule quelques tours de plus pour savoir quoi mettre au stand.',
}

/** Ce qu'il manque à chaque pneu pour être à sa pression idéale, en psi. */
export const missing = ({ tyres }: Analysis, ideal: IdealPressure) =>
  tyres.map((t, i) => (i < 2 ? ideal.front : ideal.rear) - t.pressure)

export interface Cold {
  setting: Setting
  /** Valeur du stint et valeur à mettre, dans l'unité du fichier. */
  from: number
  to: number
  /** Le réglage s'arrête avant la bonne pression. */
  short: boolean
}

/**
 * La pression à mettre au stand pour chaque roue. Dans AC, un psi de plus au
 * stand en fait un de plus à chaud. `used` donne les valeurs du stint, car le
 * setup a pu changer depuis. `null` si un réglage ou ses limites manquent.
 */
export function coldPressures(gaps: number[], settings: Setting[], used: Record<string, number>): Cold[] | null {
  const out = gaps.map((gap, i) => {
    const [axle, side] = [i < 2 ? 'front' : 'rear', i % 2 === 0 ? 'left' : 'right']
    const own = settings.filter((s) => s.kind === 'pressure')
    // Certaines voitures règlent les deux roues d'un essieu ensemble.
    const setting =
      own.find((s) => s.axle === axle && s.side === side) ?? own.find((s) => s.axle === axle && s.side === null)
    const from = setting && used[setting.id]
    if (!setting?.range || from === undefined) return null
    const { min, max, step } = setting.range
    const wanted = from + gap / (setting.scale?.factor ?? 1)
    const nearest = min + Math.round((wanted - min) / step) * step
    const to = Math.min(max - ((max - min) % step), Math.max(min, nearest))
    return { setting, from, to, short: to !== nearest }
  })
  return out.every((c) => c !== null) ? out : null
}
