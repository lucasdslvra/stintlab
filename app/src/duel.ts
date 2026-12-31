// Undercut et overcut : ce que gagne celui qui s'arrête avant, ou après, l'autre.

export interface Side {
  /** Rythme du moment, `null` s'il est inconnu. */
  paceMs: number | null
  /** Tours faits avec les pneus montés, `null` si on ne l'a pas vu s'arrêter. */
  age: number | null
}

/** Marge avant de dire que ça passe. */
export const MARGIN_MS = 500
/** Tours d'écart entre les deux arrêts qu'on envisage. */
const WAIT = 3
const OVERCUT_WAIT = 5

/** Temps perdu par tour par celui qui garde ses pneus face à celui qui en a des neufs. */
function edge(stays: Side, stops: Side, wearMs: number): number | null {
  if (stays.age === null || stops.age === null) return null
  // Sans les deux rythmes, on les suppose égaux à pneus égaux.
  const known = stays.paceMs !== null && stops.paceMs !== null
  const gap = known ? stays.paceMs! - stops.paceMs! : wearMs * (stays.age - stops.age)
  return gap + wearMs * (stops.age + 1)
}

export type Undercut =
  /** Il passe si l'autre attend au moins `laps` tours pour s'arrêter. */
  | { can: true; laps: number; aheadMs: number }
  /** Il manque `missMs` ; l'usure le permettra dans `inLaps` tours, `null` si trop loin. */
  | { can: false; missMs: number; inLaps: number | null }

/** Le poursuivant s'arrête en premier. `null` si l'usure ou l'âge des pneus est inconnu. */
export function undercut(chaser: Side, leader: Side, gapMs: number, wearMs: number, coldMs: number): Undercut | null {
  const each = wearMs > 0 ? edge(leader, chaser, wearMs) : null
  if (each === null) return null
  const need = gapMs + coldMs + MARGIN_MS
  for (let laps = 1; laps <= WAIT; laps++)
    if (each * laps >= need) return { can: true, laps, aheadMs: each * laps - gapMs - coldMs }
  // Chaque tour de plus use les deux trains : l'avantage des pneus neufs grandit d'autant.
  const wait = Math.ceil((need - each) / wearMs)
  return { can: false, missMs: need - each, inLaps: wait <= 20 ? wait : null }
}

export interface Overcut {
  can: boolean
  /** Tours à rouler de plus que l'autre. */
  laps: number
  /** Gain attendu sur lui, négatif si on perd du temps. */
  gainMs: number
}

/** Le poursuivant reste en piste quand le leader s'arrête. */
export function overcut(chaser: Side, leader: Side, gapMs: number, wearMs: number, coldMs: number): Overcut | null {
  const each = wearMs > 0 ? edge(chaser, leader, wearMs) : null
  if (each === null) return null
  const gain = (laps: number) => coldMs - each * laps
  for (let laps = 1; laps <= OVERCUT_WAIT; laps++)
    if (gain(laps) >= gapMs + MARGIN_MS) return { can: true, laps, gainMs: gain(laps) }
  const laps = each > 0 ? 1 : OVERCUT_WAIT
  return { can: false, laps, gainMs: gain(laps) }
}

/** Ce que les pneus froids du premier tour après un arrêt coûteront encore :
 *  l'écart compte déjà ce qu'ils ont fait perdre depuis la sortie. */
export const coldLeft = (age: number | null, pos: number, coldMs: number) => (age === 0 ? coldMs * (1 - pos) : 0)

/** L'écart une fois que chacun aura fait le même nombre d'arrêts. Celui qui s'est
 *  déjà arrêté a payé un temps que l'autre doit encore perdre. */
export const netGap = (gapMs: number, theirStops: number, myStops: number, lostMs: number) =>
  gapMs + (theirStops - myStops) * lostMs

export interface Seen {
  /** Avance sur moi, négative s'il est derrière. */
  gap_ms: number | null
}

/** La place à la sortie des stands si je m'arrête maintenant, et les voisins. */
export function rejoin(seen: Seen[], ahead: number, lostMs: number) {
  const cars = seen.filter((c): c is { gap_ms: number } => c.gap_ms !== null)
  const behind = cars.filter((c) => c.gap_ms <= 0).sort((a, b) => b.gap_ms - a.gap_ms)
  const passed = behind.filter((c) => c.gap_ms > -lostMs)
  const front = passed.at(-1) ?? cars.filter((c) => c.gap_ms > 0).sort((a, b) => a.gap_ms - b.gap_ms)[0]
  const next = behind[passed.length]
  return {
    place: ahead + passed.length + 1,
    frontMs: front ? front.gap_ms + lostMs : null,
    behindMs: next ? -next.gap_ms - lostMs : null,
  }
}
