import type { SetupRef, Trial } from './api'
import type { Control } from './setup'
import { ALIKE_C, alike } from './weather'

/** Un stint plus court dépend trop d'un seul tour. */
export const MIN_LAPS = 3
/** Écart de chrono qui ne départage pas deux réglages, en ms. */
const EVEN_MS = 100
/** Écart à partir duquel un gain compte, en ms. */
const MIN_GAIN_MS = 100

const mean = (values: number[]) => values.reduce((a, b) => a + b, 0) / values.length
const serious = (trials: Trial[]) => trials.filter((t) => t.valid_laps >= MIN_LAPS)

export interface Spot {
  value: number
  /** Moyenne des tours valides avec cette valeur, en ms. */
  ms: number
  stints: number
  best: boolean
}

/**
 * Le rythme obtenu avec chaque valeur déjà essayée d'un réglage. Vide tant
 * qu'il n'y en a pas deux à comparer.
 */
export function tuningWindow(trials: Trial[], { settings }: Control): Spot[] {
  const id = settings[0]!.id
  const known = serious(trials).filter((t) => t.values[id] !== undefined)
  // La piste change aussi le rythme : on reste près de celle du dernier essai.
  const near = known.filter((t) => alike(t, known[0]!))
  const groups = Map.groupBy(near, (t) => t.values[id]!)
  if (groups.size < 2) return []
  const spots = [...groups].map(([value, list]) => ({
    value,
    ms: mean(list.map((t) => t.mean_ms)),
    stints: list.length,
  }))
  const quickest = Math.min(...spots.map((s) => s.ms))
  return spots.map((s) => ({ ...s, best: s.ms - quickest <= EVEN_MS })).sort((a, b) => a.value - b.value)
}

export interface Conditions {
  setup: SetupRef
  /** Températures de piste rencontrées avec ce setup. */
  from: number
  to: number
}

const isUsed = (t: Trial): t is Trial & { setup_name: string; setup_track: string } =>
  t.setup_name !== null && t.setup_track !== null
const keyOf = (setup: SetupRef) => `${setup.track}/${setup.name}`

export function conditions(trials: Trial[]): Map<string, Conditions> {
  const out = new Map<string, Conditions>()
  for (const t of trials.filter(isUsed)) {
    const setup = { track: t.setup_track, name: t.setup_name }
    const seen = out.get(keyOf(setup))
    out.set(keyOf(setup), {
      setup,
      from: Math.min(seen?.from ?? Infinity, t.road_temp),
      to: Math.max(seen?.to ?? -Infinity, t.road_temp),
    })
  }
  return out
}

export interface Suggestion {
  setup: SetupRef
  /** Température de piste du stint qui justifie ce choix. */
  tested: number
  ms: number
}

/** Le setup le plus rapide parmi les stints roulés sur une piste semblable. */
export function forConditions(trials: Trial[], roadTemp: number): Suggestion | null {
  const near = serious(trials)
    .filter(isUsed)
    .filter((t) => Math.abs(t.road_temp - roadTemp) <= ALIKE_C)
    // Ces stints ne se départagent que dans des conditions proches.
    .filter((t, _, [last]) => alike(t, last!))
  if (near.length === 0) return null
  const best = near.reduce((a, b) => (b.mean_ms < a.mean_ms ? b : a))
  return {
    setup: { track: best.setup_track, name: best.setup_name },
    tested: best.road_temp,
    ms: best.mean_ms,
  }
}

/** `null` si un des deux setups est inconnu. */
const sameValues = (a: Trial, b: Trial) => {
  const ids = Object.keys(a.values)
  // L'essence baisse en roulant et n'est pas un réglage de la voiture.
  if (ids.length === 0 || Object.keys(b.values).length === 0) return null
  return ids.every((id) => id === 'FUEL' || a.values[id] === b.values[id])
}

const differs = (a: Trial, b: Trial) => !(sameValues(a, b) ?? a.setup_name === b.setup_name)

/**
 * Les deux stints à comparer d'abord : le dernier, et le dernier roulé avec un
 * autre setup. Si le dernier refait l'ancien setup, c'est un essai A/B/A : on
 * montre l'ancien puis le nouveau. `trials` va du plus récent au plus ancien.
 */
export function firstPair(trials: Trial[]): [before?: Trial, after?: Trial] {
  const [last, ...older] = trials
  if (!last) return []
  const others = older.filter((t) => differs(last, t))
  const other = others.find((t) => alike(last, t)) ?? others[0]
  if (!other) return [older[0], last]
  const [again] = serious([last])
  const old = again && older.slice(older.indexOf(other) + 1).find((t) => sameValues(again, t) && alike(other, t))
  return old ? [old, other] : [other, last]
}

export type Check =
  /** Pas encore de retour à l'ancien setup. */
  | { state: 'missing' }
  | { state: 'confirmed' | 'doubtful'; stint: Trial; gain: number }

/**
 * Essai A/B/A : l'ancien setup reroulé après le nouveau dit si le gain venait
 * bien du setup. `trials` va du plus récent au plus ancien.
 */
export function check(trials: Trial[], before: number, after: number): Check {
  const [a, b] = [trials.find((t) => t.id === before), trials.find((t) => t.id === after)]
  if (!a || !b || trials.indexOf(a) < trials.indexOf(b) || !differs(a, b) || !alike(a, b))
    return { state: 'missing' }
  const again = serious(trials.slice(0, trials.indexOf(b))).find((t) => sameValues(a, t) && alike(b, t))
  if (!again) return { state: 'missing' }
  const gain = mean([a.mean_ms, again.mean_ms]) - b.mean_ms
  // Le nouveau setup doit battre l'ancien les deux fois, ou perdre les deux fois.
  const both = [a, again].map((t) => t.mean_ms - b.mean_ms)
  const steady = both.every((g) => g >= MIN_GAIN_MS) || both.every((g) => g <= -MIN_GAIN_MS)
  return { state: steady ? 'confirmed' : 'doubtful', stint: again, gain }
}
