import type { RacePlan, Refuel } from './race'
import { usualWeight, type Pace } from './wear'

/** Les cases de l'écran Stratégie. Les temps sont en secondes. */
export interface Inputs {
  timed: boolean
  duration: number | null
  extraLap: boolean
  lap: number | null
  wear: number | null
  weight: number | null
  perLap: number | null
  tank: number | null
  tyreLaps: number | null
  spare: number | null
  lane: number | null
  tyres: number | null
  litre: number | null
  driver: number | null
  together: boolean
  cold: number | null
  stops: number | null
  from: number | null
  to: number | null
  tyreChanges: number | null
  driverChanges: number | null
  driverMinutes: number | null
  refuel: Refuel
}

/** Repères de départ : Assetto Corsa ne donne aucune de ces valeurs. */
const USUAL: Inputs = {
  timed: true, duration: 60, extraLap: false,
  lap: null, wear: null, weight: null, perLap: null, tank: null, tyreLaps: null, spare: 1,
  lane: 25, tyres: 10, litre: 0.3, driver: 20, together: false, cold: 1,
  stops: 0, from: null, to: null, tyreChanges: 0, driverChanges: 0, driverMinutes: null, refuel: 'free',
}

/** Ce que mesure un stint. */
export const MEASURED = ['lap', 'wear', 'weight', 'perLap', 'tank'] as const

export interface Measures {
  pace: Pace | null
  weightMs: number
  perLap: number
  tank: number
}

const round = (value: number, digits: number) => Number(value.toFixed(digits))

/** Ce que le pilote a écrit passe avant les mesures, qui passent avant les repères. */
export function filled(typed: Partial<Inputs>, measures: Measures | null, demo: boolean): Inputs {
  const found: Partial<Inputs> = {}
  if (measures) {
    const { pace, weightMs, perLap, tank } = measures
    if (pace) {
      found.lap = round(pace.lapMs / 1000, 2)
      found.weight = round(weightMs / 1000, 3)
      if (pace.wearMs !== null) found.wear = round(pace.wearMs / 1000, 3)
      // La démonstration n'use pas ses pneus : valeur d'exemple.
      else if (demo) found.wear = 0.06
    }
    if (perLap > 0) found.perLap = round(perLap, 2)
    if (tank > 0) found.tank = round(tank, 0)
  }
  return { ...USUAL, ...found, ...typed }
}

/** `null` tant qu'il manque une case indispensable. */
export function planOf(i: Inputs): RacePlan | null {
  if (!i.duration || !i.lap || !i.perLap || !i.tank) return null
  const ms = (seconds: number | null) => (seconds ?? 0) * 1000
  const lapMs = i.lap * 1000
  const stops = i.stops ?? 0
  return {
    length: i.timed ? { minutes: i.duration } : { laps: i.duration },
    extraLap: i.timed && i.extraLap,
    lapMs,
    wearMs: ms(i.wear),
    weightMs: i.weight === null ? usualWeight(lapMs) : ms(i.weight),
    perLap: i.perLap,
    spare: i.spare ?? 0,
    tank: i.tank,
    tyreLaps: i.tyreLaps,
    laneMs: ms(i.lane),
    tyreMs: ms(i.tyres),
    literMs: ms(i.litre),
    driverMs: ms(i.driver),
    together: i.together,
    coldMs: ms(i.cold),
    rules: {
      stops,
      window: stops > 0 && (i.from !== null || i.to !== null) ? [i.from ?? 0, i.to ?? i.duration] : null,
      tyreChanges: i.tyreChanges ?? 0,
      driverChanges: i.driverChanges ?? 0,
      driverMinutes: i.driverMinutes,
      refuel: i.refuel,
    },
  }
}

const key = (place: string) => `race:${place}`

/** Ce que le pilote a écrit pour cette voiture sur ce circuit. */
export function readTyped(place: string): Partial<Inputs> {
  try {
    const kept: unknown = JSON.parse(localStorage.getItem(key(place)) ?? '{}')
    if (typeof kept !== 'object' || kept === null) return {}
    // Une case d'une autre version, ou d'un autre type, ne compte pas.
    return Object.fromEntries(
      Object.entries(kept).filter(([name, value]) => {
        const usual = USUAL[name as keyof Inputs]
        if (usual === undefined) return false
        if (name === 'refuel') return ['free', 'required', 'forbidden'].includes(value as string)
        if (typeof usual === 'boolean') return typeof value === 'boolean'
        return value === null || typeof value === 'number'
      }),
    )
  } catch {
    return {}
  }
}

export const keepTyped = (place: string, typed: Partial<Inputs>) =>
  localStorage.setItem(key(place), JSON.stringify(typed))
