import type { Corner, Pass } from './api'

/** Écart moyen avec le meilleur passage qui vaut la peine d'être travaillé, en ms. */
const NOTICEABLE_MS = 50
/** Un passage à moins de ça du meilleur est aussi bon que lui, en ms. */
const AS_GOOD_MS = 20
const MIN_LAPS = 3

/** D'où vient le temps perdu dans un virage. */
export type Cause = 'setup' | 'driver' | 'both' | 'none' | 'unknown'

export function cause({ defect, loss_ms, passes }: Corner): Cause {
  if (passes.length < MIN_LAPS) return 'unknown'
  // La voiture gêne à chaque tour. Le pilote, lui, varie d'un tour à l'autre.
  const car = defect?.origin === 'setup'
  const driver = loss_ms >= NOTICEABLE_MS
  if (car) return driver ? 'both' : 'setup'
  return driver ? 'driver' : 'none'
}

export type Habit =
  | { type: 'brake_early' | 'brake_late' | 'late_throttle'; metres: number }
  | { type: 'slow_apex'; speed: number }

const mean = (values: number[]) => values.reduce((a, b) => a + b, 0) / values.length
const known = (values: (number | null)[]) => values.filter((v) => v !== null)
const fastest = (passes: Pass[]) => passes.reduce((a, b) => (b.time_ms < a.time_ms ? b : a))

/** Ce que les passages lents font autrement que le meilleur, dans l'ordre du virage. */
export function habits({ passes }: Corner): Habit[] {
  const best = fastest(passes)
  const slow = passes.filter((p) => p.loss_ms >= AS_GOOD_MS)
  if (slow.length === 0) return []
  const gap = (read: (p: Pass) => number | null) => {
    const [mine, others] = [read(best), known(slow.map(read))]
    return mine === null || others.length === 0 ? 0 : mean(others) - mine
  }
  const out: Habit[] = []
  const brake = gap((p) => p.brake_m)
  if (Math.abs(brake) >= 5) out.push({ type: brake > 0 ? 'brake_early' : 'brake_late', metres: Math.abs(brake) })
  const speed = -gap((p) => p.min_speed)
  if (speed >= 2) out.push({ type: 'slow_apex', speed })
  const throttle = gap((p) => p.throttle_m)
  if (throttle >= 8) out.push({ type: 'late_throttle', metres: throttle })
  return out
}

export interface Braking {
  /** En mètres avant le point le plus lent. */
  mean: number
  /** Écart moyen d'un tour à l'autre, en mètres. */
  spread: number
  best: number
  /** Mètres à gagner en freinant toujours comme au meilleur passage. */
  gain: number
}

/** `null` si le virage se prend sans freiner. */
export function braking({ passes }: Corner): Braking | null {
  const points = known(passes.map((p) => p.brake_m))
  const best = fastest(passes).brake_m
  if (best === null || points.length < passes.length) return null
  const middle = mean(points)
  return {
    mean: middle,
    spread: mean(points.map((p) => Math.abs(p - middle))),
    best,
    gain: Math.max(0, middle - best),
  }
}
