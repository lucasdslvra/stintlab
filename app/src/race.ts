export interface RacePlan {
  /** Durée de la course, en tours ou en minutes. */
  length: { laps: number } | { minutes: number }
  lapMs: number
  perLap: number
  /** Tours d'essence en plus, par sécurité. */
  spare: number
  tank: number
  /** Tours qu'un train de pneus peut faire, `null` sans limite. */
  tyreLaps: number | null
  /** Temps perdu par arrêt, en secondes. */
  stopSeconds: number
}

export interface Relay {
  laps: number
  /** Essence à mettre avant ce relais, en litres. */
  fuel: number
  /** Pneus neufs avant ce relais. */
  tyres: boolean
}

export interface Strategy {
  laps: number
  /** Essence pour toute la course, marge comprise. */
  fuel: number
  relays: Relay[]
  /** Ce qui oblige à s'arrêter. */
  limit: 'fuel' | 'tyres' | null
  totalMs: number
}

/** Les arrêts, tels que l'assistant vocal les annonce. */
export function pitStops({ relays }: Strategy): { after: number; tyres: boolean }[] {
  let after = relays[0]!.laps
  return relays.slice(1).map((r) => {
    const stop = { after, tyres: r.tyres }
    after += r.laps
    return stop
  })
}

/** Nombre de tours à couvrir : un tour commencé se termine. */
export function raceLaps({ length, lapMs }: Pick<RacePlan, 'length' | 'lapMs'>): number {
  return Math.max(1, Math.ceil('laps' in length ? length.laps : (length.minutes * 60_000) / lapMs))
}

/** Rend `null` si le réservoir ne tient même pas un tour. */
export function strategy(plan: RacePlan): Strategy | null {
  const { perLap, spare, tank, tyreLaps, lapMs, stopSeconds } = plan
  // La marge reste dans le réservoir : elle réduit chaque relais.
  const byFuel = Math.floor(tank / perLap - spare + 1e-6)
  const longest = Math.floor(Math.min(byFuel, tyreLaps ?? Infinity))
  if (!(longest >= 1)) return null

  // Chaque arrêt prend du temps : une course en minutes compte alors moins de tours.
  let laps = raceLaps(plan)
  let count = Math.ceil(laps / longest)
  if ('minutes' in plan.length) {
    const rolling = plan.length.minutes * 60_000 - (count - 1) * stopSeconds * 1000
    laps = Math.max(1, Math.ceil(rolling / lapMs))
    count = Math.ceil(laps / longest)
  }
  // Relais égaux, les plus longs d'abord.
  let worn = 0
  const relays = Array.from({ length: count }, (_, i) => {
    const mine = Math.floor(laps / count) + (i < laps % count ? 1 : 0)
    const tyres = i > 0 && worn + mine > (tyreLaps ?? Infinity)
    worn = tyres ? mine : worn + mine
    return { laps: mine, fuel: Math.ceil((mine + (i === 0 ? spare : 0)) * perLap - 1e-6), tyres }
  })
  return {
    laps,
    fuel: Math.ceil((laps + spare) * perLap - 1e-6),
    relays,
    limit: count === 1 ? null : byFuel <= (tyreLaps ?? Infinity) ? 'fuel' : 'tyres',
    totalMs: laps * lapMs + (count - 1) * stopSeconds * 1000,
  }
}
