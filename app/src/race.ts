// Calcul de la stratégie de course : quand s'arrêter, et pour quoi faire.

export type Refuel = 'free' | 'required' | 'forbidden'

/** Ce que le règlement impose. */
export interface Rules {
  /** Arrêts obligatoires. */
  stops: number
  /** Où les faire : en tours bouclés, ou en minutes si la course est en minutes. */
  window: [from: number, to: number] | null
  tyreChanges: number
  driverChanges: number
  /** Durée maxi d'affilée au volant, en minutes. */
  driverMinutes: number | null
  refuel: Refuel
}

export const NO_RULES: Rules = {
  stops: 0, window: null, tyreChanges: 0, driverChanges: 0, driverMinutes: null, refuel: 'free',
}

/** Où en est une course déjà commencée. */
export interface Progress {
  laps: number
  fuel: number
  /** Tours faits avec les pneus montés. */
  age: number
  stops: number
  ms: number
}

export interface RacePlan {
  /** Durée de la course, en tours ou en minutes. */
  length: { laps: number } | { minutes: number }
  /** Un tour de plus une fois le temps écoulé. */
  extraLap: boolean
  /** Temps au tour avec des pneus neufs et un demi-réservoir. */
  lapMs: number
  /** Temps perdu à chaque tour de plus avec les mêmes pneus. */
  wearMs: number
  /** Temps perdu au tour par litre à bord. */
  weightMs: number
  perLap: number
  /** Tours d'essence en plus, par sécurité. */
  spare: number
  tank: number
  /** Tours qu'un train de pneus peut faire, `null` sans limite. */
  tyreLaps: number | null
  /** Temps perdu à traverser les stands, sans rien y faire. */
  laneMs: number
  tyreMs: number
  literMs: number
  driverMs: number
  /** Tout se fait en même temps, au lieu de l'un après l'autre. */
  together: boolean
  /** Temps perdu au premier tour en pneus froids. */
  coldMs: number
  rules: Rules
  from?: Progress
}

export interface Relay {
  laps: number
  /** Essence à mettre avant ce relais, en litres. */
  fuel: number
  /** Pneus neufs avant ce relais. */
  tyres: boolean
  /** Autre pilote pour ce relais. */
  driver: boolean
}

export interface Stop {
  /** Tours bouclés au moment de s'arrêter. */
  after: number
  /** Temps de course à l'entrée des stands. */
  atMs: number
  /** Temps perdu par cet arrêt, traversée comprise. */
  lostMs: number
  /** Premier et dernier tour où s'arrêter ne coûte presque rien de plus. */
  window: [from: number, to: number]
}

export interface Strategy {
  /** Tours de toute la course. */
  laps: number
  /** Ceux qui restent à faire. */
  relays: Relay[]
  stops: Stop[]
  /** De maintenant à l'arrivée si la course est commencée. */
  totalMs: number
  /** Temps perdu par rapport à la meilleure stratégie. */
  behindMs: number
}

/** Les arrêts, tels que l'assistant vocal les annonce. */
export const pitStops = ({ stops, relays }: Strategy) =>
  stops.map((s, i) => ({ after: s.after, tyres: relays[i + 1]!.tyres, lost_ms: s.lostMs }))

export interface Strategies {
  /** La meilleure d'abord, une par nombre d'arrêts. */
  options: Strategy[]
  /** Le choix ne change pas si l'usure est un peu plus faible ou plus forte. */
  sure: boolean
}

/** Écart accepté pour dire qu'un tour d'arrêt convient encore. */
const WINDOW_MS = 2_000
/** Deux stratégies plus proches que ça se valent. */
export const CLOSE_MS = 3_000
/** Ce que vaut chaque unité en trop : bien plus qu'une course entière. */
const FORBIDDEN = 1e9
const EPS = 1e-6
const SHOWN = 4
/** Une stratégie qui perd plus que ça n'apprend rien. */
const USELESS_MS = 40_000
/** Au-delà, chercher moins finement suffit, et le calcul reste immédiat. */
const FEW = 6
/** Au-delà, ce n'est plus une stratégie. */
const MOST_STOPS = 60

interface Run {
  cost: number
  ok: boolean
  totalMs: number
  lastLapMs: number
  relays: Relay[]
  stops: Omit<Stop, 'window'>[]
}

/** Le déroulé d'une course de `laps` tours arrêtée après chaque tour de `cuts`. */
export function run(p: RacePlan, laps: number, cuts: number[]): Run {
  const n = cuts.length
  const { rules, from } = p
  const start = from?.laps ?? 0
  const lengths = [...cuts, laps].map((end, i) => end - (cuts[i - 1] ?? start))
  let broken = 0
  for (const l of lengths) broken += Math.max(0, 1 - l)

  // La marge reste dans le réservoir pendant toute la course.
  const reserve = p.spare * p.perLap
  // Déjà entamée en course, elle n'empêche pas de rentrer à la fin du tour : l'arrêt la remet.
  const margin = from ? Math.min(reserve, Math.max(0, from.fuel - p.perLap)) : reserve
  const needs = lengths.map((l) => l * p.perLap)
  if (n > 0) needs[1]! += reserve - margin
  const all = needs.slice(1).reduce((a, b) => a + b, 0)
  const extras: number[] = []
  if (from) extras.push(from.fuel - needs[0]! - margin)
  else if (rules.refuel === 'forbidden') extras.push(all)
  else {
    extras.push(0)
    // Partir plus lourd évite de remplir au stand : utile si le poids coûte moins.
    let room = p.tank - needs[0]! - reserve
    let more = 0
    for (let j = 1; j <= n && room > EPS && p.weightMs * (cuts[j - 1]! - start) < p.literMs; j++) {
      const add = Math.min(room, needs[j]!)
      more += add
      room -= add
    }
    if (more > EPS) extras.push(more)
  }

  const drivers = pickDrivers(p, lengths)
  broken += drivers.broken
  const done = from?.stops ?? 0
  broken += Math.max(0, rules.stops - done - n)

  let best: Run | null = null
  for (const extra of extras) {
    const found = withFuel(extra)
    if (!best || found.cost < best.cost) best = found
  }
  return best!

  function withFuel(extra: number): Run {
    let bad = broken + (extra < -EPS ? 1 - extra : 0)
    let left = Math.max(0, extra)
    const adds = [0]
    const loads = [needs[0]! + margin + left]
    for (let j = 1; j <= n; j++) {
      const used = Math.min(left, needs[j]!)
      left -= used
      adds.push(needs[j]! - used)
      loads.push(needs[j]! + (j === 1 ? margin : reserve) + left)
    }
    for (const load of loads) bad += load > p.tank + EPS ? 1 + load - p.tank : 0
    const filled = adds.reduce((a, b) => a + b, 0)
    if (rules.refuel === 'forbidden' && filled > EPS) bad += 1 + filled
    if (rules.refuel === 'required' && filled < 1 && done === 0) bad += 1

    const service = (j: number, tyres: boolean) => {
      const jobs = [adds[j]! * p.literMs, drivers.at[j] ? p.driverMs : 0, tyres ? p.tyreMs : 0]
      return p.together ? Math.max(...jobs) : jobs.reduce((a, b) => a + b, 0)
    }
    const tyres = pickTyres(p, lengths, Math.max(0, rules.tyreChanges - done), service)
    bad += tyres.broken

    let ms = 0
    let age = from?.age ?? 0
    let lastLapMs = 0
    let driven = age * p.lapMs
    const most = rules.driverMinutes === null ? Infinity : rules.driverMinutes * 60_000
    const stops: Run['stops'] = []
    lengths.forEach((l, j) => {
      if (j > 0) {
        const lostMs = p.laneMs + service(j, tyres.at[j]!)
        stops.push({ after: cuts[j - 1]!, atMs: (from?.ms ?? 0) + ms, lostMs })
        ms += lostMs
        if (tyres.at[j]) {
          age = 0
          ms += p.coldMs
        }
      }
      const lap = (i: number) =>
        p.lapMs + p.wearMs * (age + i) + p.weightMs * (loads[j]! - p.perLap * (i + 0.5) - p.tank / 2)
      // Somme d'une suite régulière : la moyenne des deux bouts.
      const relayMs = (l * (lap(0) + lap(l - 1))) / 2
      ms += relayMs
      driven = (drivers.at[j] ? 0 : driven) + relayMs + (tyres.at[j] ? p.coldMs : 0)
      if (driven > most) bad += 1 + (driven - most) / p.lapMs
      lastLapMs = lap(l - 1)
      age += l
    })

    if (rules.window && rules.stops > done) {
      const [open, close] = rules.window
      const places = stops.map((s) => ('minutes' in p.length ? s.atMs / 60_000 : s.after))
      const missed = places.map((at) => Math.max(0, open - at, at - close)).sort((a, b) => a - b)
      for (const m of missed.slice(0, rules.stops - done)) bad += m > EPS ? 1 + m : 0
    }
    return {
      cost: ms + bad * FORBIDDEN,
      ok: bad < EPS,
      totalMs: ms,
      lastLapMs,
      stops,
      relays: lengths.map((l, j) => ({
        laps: l,
        fuel: Math.max(0, Math.ceil((j === 0 ? loads[0]! : adds[j]!) - EPS)),
        tyres: tyres.at[j]!,
        driver: drivers.at[j]!,
      })),
    }
  }
}

/** Change de pilote quand il le faut, puis aux derniers arrêts pour le compte. */
function pickDrivers({ rules, lapMs, wearMs, from }: RacePlan, lengths: number[]) {
  const at = lengths.map(() => false)
  const most = rules.driverMinutes === null ? Infinity : rules.driverMinutes * 60_000
  let broken = 0
  // Rien ne dit quand le pilote a pris le volant : au dernier arrêt, sans doute.
  let driven = (from?.age ?? 0) * lapMs
  const spent = (l: number) => l * (lapMs + (wearMs * (l - 1)) / 2)
  let count = from?.stops ?? 0
  lengths.forEach((l, j) => {
    const mine = spent(l)
    if (j > 0 && driven + mine > most) {
      at[j] = true
      count += 1
      driven = 0
    }
    driven += mine
    if (driven > most) broken += 1 + (driven - most) / lapMs
  })
  for (let j = at.length - 1; j > 0 && count < rules.driverChanges; j--)
    if (!at[j]) {
      at[j] = true
      count += 1
    }
  return { at, broken: broken + Math.max(0, rules.driverChanges - count) }
}

/** Les arrêts où changer les pneus coûte le moins, avec au moins `least` changements. */
function pickTyres(p: RacePlan, lengths: number[], least: number, service: (j: number, tyres: boolean) => number) {
  const n = lengths.length
  // Coût et prédécesseur du meilleur choix : pneus montés au relais `j`, `k` changements faits.
  const costs: number[][] = []
  const before: number[][] = []
  const until = [0]
  for (const l of lengths) until.push(until[until.length - 1]! + l)
  /** Temps perdu par l'usure du relais `i` jusqu'au relais `j`, exclu. */
  const worn = (i: number, j: number) => {
    const l = until[j]! - until[i]!
    const age = i === 0 ? (p.from?.age ?? 0) : 0
    const over = p.tyreLaps === null ? 0 : Math.max(0, age + l - p.tyreLaps)
    return p.wearMs * (age * l + (l * (l - 1)) / 2) + (over > EPS ? (1 + over) * FORBIDDEN : 0)
  }
  const most = Math.min(least, n - 1)
  for (let j = 0; j < n; j++) {
    costs.push(Array<number>(most + 1).fill(Infinity))
    before.push(Array<number>(most + 1).fill(0))
    if (j === 0) {
      costs[0]![0] = 0
      continue
    }
    const change = service(j, true) - service(j, false) + p.coldMs
    for (let i = 0; i < j; i++) {
      const lost = worn(i, j) + change
      for (let k = 0; k <= most; k++) {
        const next = Math.min(most, k + 1)
        const cost = costs[i]![k]! + lost
        if (cost < costs[j]![next]!) {
          costs[j]![next] = cost
          // `k` peut rester au maximum : on retient les deux.
          before[j]![next] = i * (most + 1) + k
        }
      }
    }
  }
  let end = 0
  let cost = Infinity
  for (let j = 0; j < n; j++) {
    const total = costs[j]![most]! + worn(j, n)
    if (total < cost) {
      cost = total
      end = j
    }
  }
  const at = lengths.map(() => false)
  let k = most
  for (let j = end; j > 0; ) {
    at[j] = true
    const from = before[j]![k]!
    j = Math.floor(from / (most + 1))
    k = from % (most + 1)
  }
  return { at, broken: least - most + (p.tyreLaps === null ? 0 : tooWorn(p, lengths, at)) }
}

function tooWorn(p: RacePlan, lengths: number[], at: boolean[]): number {
  let age = p.from?.age ?? 0
  let broken = 0
  lengths.forEach((l, j) => {
    if (at[j]) age = 0
    age += l
    const over = age - p.tyreLaps!
    const ends = j === lengths.length - 1 || at[j + 1]
    if (ends && over > EPS) broken += 1 + over
  })
  return broken
}

/** Le meilleur découpage pour ce nombre d'arrêts : on part de plusieurs
 *  découpages simples et on déplace les arrêts tant que ça rapporte. */
function place(p: RacePlan, laps: number, count: number): { cuts: number[]; run: Run } {
  const start = p.from?.laps ?? 0
  const left = laps - start
  const even = Array.from({ length: count }, (_, i) => start + Math.round(((i + 1) * left) / (count + 1)))
  const starts = [even]
  // Un premier ou un dernier relais plus long que les autres.
  for (const part of count > 0 && count <= FEW ? [0.3, 0.7] : []) {
    const first = Math.round(left * part)
    starts.push(Array.from({ length: count }, (_, i) => start + first + Math.round((i * (left - first)) / count)))
  }
  if (p.rules.window && count > 0) {
    // Dans la fenêtre, puis avant ou après elle.
    const scale = 'minutes' in p.length ? 60_000 / p.lapMs : 1
    const [open, close] = p.rules.window.map((w) => Math.min(laps - 1, Math.max(start + 1, Math.round(w * scale)))) as [number, number]
    const inside = Math.min(count, Math.max(1, p.rules.stops - (p.from?.stops ?? 0)))
    const spread = (n: number, a: number, b: number) =>
      Array.from({ length: n }, (_, i) => Math.round(a + ((i + 1) * (b - a)) / (n + 1)))
    for (let early = 0; early <= count - inside; early++)
      starts.push([
        ...spread(early, start, open),
        ...spread(inside, open, close),
        ...spread(count - inside - early, close, laps),
      ])
  }
  let best: { cuts: number[]; run: Run } | null = null
  for (const first of starts) {
    let cuts = first
    let now = run(p, laps, cuts)
    for (let step = Math.max(1, Math.floor(left / (count + 1) / 4)); count > 0; ) {
      let better: { cuts: number[]; run: Run } | null = null
      for (let i = 0; i < count; i++)
        for (let j = i; j < count; j++) {
          // Beaucoup d'arrêts : les déplacer un par un ou tous les suivants suffit.
          if (count > FEW && j !== i && j !== count - 1) continue
          for (const by of [-step, step]) {
            const moved = cuts.map((c, k) => (k >= i && k <= j ? c + by : c))
            const next = run(p, laps, moved)
            if (next.cost < (better?.run.cost ?? now.cost) - EPS) better = { cuts: moved, run: next }
          }
        }
      if (better) {
        cuts = better.cuts
        now = better.run
      } else if (step > 1) step = Math.floor(step / 2)
      else break
    }
    if (!best || now.cost < best.run.cost) best = { cuts, run: now }
  }
  return best!
}

/** Une course en minutes finit au premier passage sur la ligne après la fin du temps. */
function finish(p: RacePlan, count: number): { laps: number; cuts: number[]; run: Run } | null {
  const start = p.from?.laps ?? 0
  if ('laps' in p.length) {
    const laps = Math.max(1, Math.ceil(p.length.laps))
    return laps - start > count ? { laps, ...place(p, laps, count) } : null
  }
  const end = p.length.minutes * 60_000 - (p.from?.ms ?? 0)
  const extra = p.extraLap ? 1 : 0
  let laps = start + Math.max(count + 1, Math.ceil((end - count * p.laneMs) / p.lapMs) + extra)
  let longest: { laps: number; cuts: number[]; run: Run } | null = null
  const seen = new Set<number>()
  while (!seen.has(laps) && seen.size < 12) {
    seen.add(laps)
    const found = place(p, laps, count)
    if (!longest || laps > longest.laps) longest = { laps, ...found }
    // Heure du dernier passage sur la ligne, sans le tour de plus.
    const line = found.run.totalMs - extra * found.run.lastLapMs
    const spare = line - end
    if (spare < 0) laps += Math.max(1, Math.floor(-spare / (p.lapMs * 1.1)))
    else if (spare >= found.run.lastLapMs && laps - 1 - start > count) laps -= Math.max(1, Math.floor(spare / (found.run.lastLapMs * 1.1)))
    else return { laps, ...found }
    laps = Math.max(start + count + 1, laps)
  }
  // Entre deux nombres de tours, on garde le plus grand : de l'essence en trop vaut mieux.
  return longest
}

interface Found {
  count: number
  laps: number
  cuts: number[]
  run: Run
}

function search(p: RacePlan, only?: number[]): Found[] {
  const start = p.from?.laps ?? 0
  const done = p.from?.stops ?? 0
  if (only)
    return only.flatMap((count) => {
      const found = finish(p, count)
      return found?.run.ok ? [{ count, ...found }] : []
    })
  const longest = Math.floor(
    Math.min(p.rules.refuel === 'forbidden' ? Infinity : p.tank / p.perLap - p.spare + EPS, p.tyreLaps ?? Infinity),
  )
  if (!(longest >= 1)) return []
  const about = 'laps' in p.length ? p.length.laps : Math.floor((p.length.minutes * 60_000) / (p.lapMs * 1.5))
  const forced = Math.max(p.rules.stops, p.rules.tyreChanges, p.rules.driverChanges) - done
  // Une course commencée part avec l'essence et les pneus du moment : on essaie depuis zéro.
  const least = Math.max(0, forced, p.from ? 0 : Math.ceil((about - start) / longest) - 1)
  const out: Found[] = []
  let misses = 0
  for (let count = least; count <= MOST_STOPS && out.length < SHOWN && misses < 12; count++) {
    const found = finish(p, count)
    if (!found) break
    if (found.run.ok) out.push({ count, ...found })
    else if (out.length > 0) break
    else misses += 1
  }
  return out
}

/** Une course en minutes : un tour de plus compte autant que le temps d'un tour. */
const score = (p: RacePlan, f: Found, most: number) => f.run.totalMs + (most - f.laps) * p.lapMs

function ranked(p: RacePlan, only?: number[]): { found: Found; behindMs: number }[] {
  const all = search(p, only)
  const most = Math.max(...all.map((f) => f.laps))
  const list = all.map((found) => ({ found, behindMs: score(p, found, most) }))
  list.sort((a, b) => a.behindMs - b.behindMs)
  const first = list[0]?.behindMs ?? 0
  return list.map((l) => ({ ...l, behindMs: l.behindMs - first }))
}

/** Autour de chaque arrêt, les tours où il ne coûte presque rien de plus. */
function windowOf(p: RacePlan, { laps, cuts, run: best }: Found, i: number): [number, number] {
  const reach = (way: 1 | -1) => {
    let by = 0
    for (;;) {
      const moved = cuts.map((c, k) => (k === i ? c + by + way : c))
      const next = run(p, laps, moved)
      if (!next.ok || next.totalMs > best.totalMs + WINDOW_MS) return cuts[i]! + by
      by += way
    }
  }
  return [reach(-1), reach(1)]
}

/** Rend une liste vide si aucune stratégie ne respecte tout. */
export function strategies(plan: RacePlan): Strategies {
  const list = ranked(plan)
  const best = list[0]
  if (!best) return { options: [], sure: false }
  const counts = list.map((l) => l.found.count)
  const holds = [0.7, 1.3].every(
    (k) => ranked({ ...plan, wearMs: plan.wearMs * k }, counts)[0]?.found.count === best.found.count,
  )
  return {
    options: list.filter((l) => l.behindMs <= USELESS_MS).map(({ found, behindMs }) => ({
      laps: found.laps,
      relays: found.run.relays,
      stops: found.run.stops.map((s, i) => ({ ...s, window: windowOf(plan, found, i) })),
      totalMs: found.run.totalMs,
      behindMs,
    })),
    sure: holds && (list[1]?.behindMs ?? Infinity) >= CLOSE_MS,
  }
}

/** S'arrêter dès la fin de ce tour : ce que ça coûte sur toute la course,
 *  `null` si l'essence, les pneus ou le règlement ne le permettent pas. */
export function stopNow(plan: RacePlan, { laps, stops, totalMs }: Strategy): number | null {
  if (stops.length === 0) return null
  const cuts = [(plan.from?.laps ?? 0) + 1, ...stops.slice(1).map((s) => s.after)]
  const now = run(plan, laps, cuts)
  return now.ok ? Math.max(0, now.totalMs - totalMs) : null
}
