import { useState } from 'react'
import type { Snapshot } from './api'

/** Nombre de morceaux dans un tour. */
export const PLACES = 400
/** Un tour suivi à partir de plus loin que ça a manqué la ligne. */
const NEAR_START = 0.03

type Speeds = (number | null)[]

export interface SpeedTrace {
  /** Tour suivi en ce moment. */
  lap: number
  current: Speeds
  /** Dernier morceau rempli, −1 avant le premier. */
  last: number
  /** Le meilleur tour du stint, s'il a été suivi du début à la fin. */
  best: { lap: number; speeds: Speeds } | null
  /** Tours déjà bouclés dans le stint. */
  laps: number
}

const blank = (): Speeds => Array.from({ length: PLACES }, () => null)
export const NO_TRACE: SpeedTrace = { lap: 0, current: blank(), last: -1, best: null, laps: 0 }

/** Ajoute une image de télémétrie à la vitesse du tour en cours. */
export function follow(trace: SpeedTrace, { live, stint }: Pick<Snapshot, 'live' | 'stint'>): SpeedTrace {
  let next = trace
  // Un nouveau stint repart de zéro.
  if (stint.laps.length < next.laps) next = NO_TRACE
  if (stint.laps.length !== next.laps) {
    const lap = stint.laps.at(-1)
    const whole = next.current[0] !== null && next.last > PLACES * (1 - NEAR_START)
    if (lap?.status === 'valid' && lap.time_ms === stint.best_ms)
      // Mieux vaut aucune référence qu'un tour qui n'est plus le meilleur.
      next = { ...next, best: whole && lap.number === next.lap ? { lap: lap.number, speeds: next.current } : null }
    next = { ...next, laps: stint.laps.length }
  }
  if (!live || stint.state !== 'running') return next

  const place = Math.min(PLACES - 1, Math.max(0, Math.floor(live.pos * PLACES)))
  // Le jeu peut remettre la voiture au stand au milieu d'un tour.
  if (stint.current_lap !== next.lap || place < next.last - PLACES / 2)
    next = { ...next, lap: stint.current_lap, current: blank(), last: -1 }
  if (place <= next.last) return next
  const current = [...next.current]
  const from = next.last < 0 ? (place < PLACES * NEAR_START ? 0 : place) : next.last + 1
  const before = next.last < 0 ? live.speed : next.current[next.last]!
  for (let i = from; i <= place; i += 1)
    current[i] = before + ((live.speed - before) * (i - next.last)) / (place - next.last)
  return { ...next, current, last: place }
}

export function useSpeedTrace(snapshot: Snapshot | null): SpeedTrace {
  const [state, setState] = useState<{ snapshot: Snapshot | null; trace: SpeedTrace }>({ snapshot: null, trace: NO_TRACE })
  if (snapshot === null || snapshot === state.snapshot) return state.trace
  const trace = follow(state.trace, snapshot)
  setState({ snapshot, trace })
  return trace
}
