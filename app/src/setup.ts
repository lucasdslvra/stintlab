import type { Advice, Axle, Corner, Garage, Kind, Move, Setting, Setup, SetupRef } from './api'
import { cornerName, num } from './format'
import { amount, inUnit, tempGap } from './units'

export const GROUPS: { id: string; label: string; kinds: Kind[] }[] = [
  { id: 'tyres', label: 'Pneus', kinds: ['compound', 'pressure'] },
  { id: 'geometry', label: 'Géométrie', kinds: ['camber', 'toe'] },
  { id: 'suspension', label: 'Suspension', kinds: ['anti_roll', 'spring', 'ride_height', 'packer', 'bump_stop'] },
  { id: 'dampers', label: 'Amortisseurs', kinds: ['slow_bump', 'fast_bump', 'slow_rebound', 'fast_rebound'] },
  { id: 'diff', label: 'Différentiel', kinds: ['diff_power', 'diff_coast', 'diff_preload'] },
  { id: 'aero', label: 'Aéro', kinds: ['wing'] },
  { id: 'brakes', label: 'Freins', kinds: ['brake_bias', 'brake_power', 'abs'] },
  { id: 'gears', label: 'Rapports', kinds: ['gear', 'final_gear'] },
  { id: 'fuel', label: 'Essence et course', kinds: ['fuel'] },
  { id: 'other', label: 'Autres', kinds: ['traction_control', 'engine_limiter', 'other'] },
]

export const NAMES: Record<Kind, string> = {
  compound: 'Gomme',
  pressure: 'Pression',
  camber: 'Carrossage',
  toe: 'Pincement',
  anti_roll: 'Barre antiroulis',
  spring: 'Ressorts',
  ride_height: 'Hauteur',
  packer: 'Débattement',
  bump_stop: 'Butées',
  slow_bump: 'Compression lente',
  fast_bump: 'Compression rapide',
  slow_rebound: 'Détente lente',
  fast_rebound: 'Détente rapide',
  diff_power: 'Différentiel, accélération',
  diff_coast: 'Différentiel, décélération',
  diff_preload: 'Différentiel, précharge',
  wing: 'Aileron',
  brake_bias: 'Répartition des freins',
  brake_power: 'Puissance de freinage',
  fuel: 'Carburant',
  gear: 'Rapport',
  final_gear: 'Pont',
  abs: 'ABS',
  traction_control: 'Antipatinage',
  engine_limiter: 'Limiteur moteur',
  other: 'Réglage',
}

const axleName = (axle: Axle | null) => (axle === null ? '' : axle === 'front' ? ' avant' : ' arrière')

export function settingName({ id, kind, axle, label }: Pick<Setting, 'id' | 'kind' | 'axle' | 'label'>): string {
  const number = id.match(/\d+$/)?.[0]
  if (kind === 'other') return label ?? id
  // Dans les fichiers, la première porte le numéro 2.
  if (kind === 'gear' && number) return `Rapport ${id.startsWith('INTERNAL') ? Number(number) - 1 : number}`
  if (kind === 'wing' && !axle) return label ?? `Aileron ${number ?? ''}`.trim()
  return NAMES[kind] + axleName(axle)
}

const UNITS: Partial<Record<Kind, string>> = {
  pressure: 'psi',
  camber: '°',
  fuel: 'L',
  brake_bias: '% à l’avant',
  brake_power: '%',
  diff_power: '%',
  diff_coast: '%',
  engine_limiter: '%',
}

/** Valeur telle que le jeu l'affiche, sans unité. */
export function settingValue(s: Setting, value = s.value): string {
  const choice = s.choices[value]
  if (choice !== undefined) return s.kind === 'compound' ? choice : choice.replace('.', ',')
  if (s.clicks || !s.scale) return num(value)
  return num(s.scale.offset + value * s.scale.factor, 1)
}

export function settingUnit(s: Setting): string {
  if (s.choices.length > 0) return ''
  if (s.clicks) return 'clics'
  return UNITS[s.kind] ?? ''
}

export const withUnit = (s: Setting, value = s.value) => {
  const unit = settingUnit(s)
  return settingValue(s, value) + (unit === '' ? '' : unit === '°' ? '°' : `\u00a0${unit}`)
}

/** Ce que valent les clics, quand la voiture le dit. */
export function realValue(s: Setting, value = s.value): string | null {
  if (!s.clicks || !s.scale) return null
  const real = s.scale.offset + value * s.scale.factor
  return num(real, Number.isInteger(real) ? 0 : 2)
}

/** Un réglage à l'écran : la roue gauche et la droite d'un même essieu, ou un seul. */
export interface Control {
  key: string
  name: string
  kind: Kind
  settings: Setting[]
}

const pairOf = (s: Setting) => `${s.kind}-${s.axle}-${s.kind === 'other' ? s.id.replace(/_[LR][FR]$/, '') : ''}`
const limitsOf = ({ range, scale, clicks, choices }: Setting) => JSON.stringify([range, scale, clicks, choices])

/**
 * Chaque pneu a sa propre pression. Les autres réglages vont par essieu, sauf
 * si la voiture n'a pas les mêmes limites des deux côtés.
 */
export function controls(settings: Setting[]): Control[] {
  const alone = (s: Setting) =>
    s.kind === 'pressure' ||
    settings.some((o) => o.side && o.side !== s.side && pairOf(o) === pairOf(s) && limitsOf(o) !== limitsOf(s))
  const out = new Map<string, Control>()
  for (const s of settings) {
    const split = s.side !== null && alone(s)
    const key = s.side && !split ? pairOf(s) : s.id
    const control = out.get(key)
    const side = s.side === 'left' ? 'gauche' : 'droit'
    const name = settingName(s) + (!split ? '' : s.kind === 'pressure' ? ` ${side}` : `, côté ${side}`)
    if (control) control.settings.push(s)
    else out.set(key, { key, name, kind: s.kind, settings: [s] })
  }
  return [...out.values()]
}

/** Les réglages d'une famille, dans l'ordre de `GROUPS`, l'avant d'abord. */
export function controlsIn(all: Control[], kinds: Kind[]): Control[] {
  const rank = ({ kind, settings: [s] }: Control) => kinds.indexOf(kind) * 2 + (s!.axle === 'rear' ? 1 : 0)
  return all.filter((c) => kinds.includes(c.kind)).sort((a, b) => rank(a) - rank(b))
}

/** Une seule valeur si les deux roues sont réglées pareil. */
export function showPair(settings: Setting[], valueOf: (s: Setting) => number): string {
  const shown = settings.map((s) => settingValue(s, valueOf(s)))
  return new Set(shown).size === 1 ? shown[0]! : shown.join(' / ')
}

export interface Difference {
  key: string
  name: string
  kind: Kind
  from: string
  to: string
  move: Move
}

/** Un rapport se compare par sa démultiplication, pas par sa place dans la liste. */
const size = (s: Setting, value: number) =>
  s.kind === 'gear' || s.kind === 'final_gear' ? Number(s.choices[value] ?? value) : value

/** Réglages qui changent entre `from` et la valeur que donne `to`. */
export function differences(from: Setting[], to: (id: string) => number | undefined): Difference[] {
  return controls(from).flatMap(({ key, name, kind, settings }) => {
    const target = (s: Setting) => to(s.id) ?? s.value
    const change = settings.reduce((sum, s) => sum + size(s, target(s)) - size(s, s.value), 0)
    if (settings.every((s) => target(s) === s.value)) return []
    const unit = settingUnit(settings[0]!)
    const suffix = unit === '' || unit === '°' ? unit : `\u00a0${unit}`
    return {
      key,
      name,
      kind,
      from: showPair(settings, (s) => s.value) + suffix,
      to: showPair(settings, target) + suffix,
      move: { kind, axle: settings[0]!.axle, up: change > 0 },
    }
  })
}

/** Les pressions se corrigent d'un coup, comme les deux côtés d'un essieu : un seul essai. */
export const attempts = (changes: Difference[]) =>
  new Set(changes.map(({ key, kind, move }) => (kind === 'pressure' ? kind : kind === 'other' || !move.axle ? key : `${kind}-${move.axle}`))).size

/** Un sens par essieu. Deux côtés réglés en sens contraire n'apprennent rien. */
export function movesOf(changes: Difference[]): Move[] {
  const axles = Map.groupBy(changes, ({ kind, move }) => `${kind}-${move.axle}`)
  return [...axles.values()].filter((list) => list.every((c) => c.move.up === list[0]!.move.up)).map(([c]) => c!.move)
}

export interface Fixed {
  /** Famille de réglages, voir `GROUPS`. */
  group: string
  name: string
  /** Vide quand la voiture ne propose simplement pas ce réglage. */
  why: string
}

const AXLED: Kind[] = [
  'pressure', 'camber', 'toe', 'anti_roll', 'spring', 'ride_height', 'packer', 'bump_stop', 'slow_bump', 'fast_bump',
  'slow_rebound', 'fast_rebound', 'wing',
]

/** Ce que beaucoup de voitures laissent régler, et pas celle-ci. Vide si ses limites sont inconnues. */
export function fixedOf({ settings, locked, limits_known }: Setup): Fixed[] {
  if (!limits_known) return []
  const out = new Map<string, Fixed>()
  const add = (kind: Kind, name: string, why = '') =>
    out.set(name, { group: GROUPS.find((g) => g.kinds.includes(kind))!.id, name, why })
  for (const s of locked) {
    if (s.why === 'one_choice') add(s.kind, NAMES[s.kind], `un seul choix, ${s.label}`)
    else add(s.kind, settingName(s), s.why === 'no_limits' ? 'la voiture ne donne pas ses limites' : 'absent de ce setup')
  }
  for (const kind of Object.keys(NAMES) as Kind[]) {
    const own = [...settings, ...locked].filter((s) => s.kind === kind)
    if (kind === 'other') continue
    if (kind === 'gear') {
      if (own.length === 0) add(kind, 'Rapports de la boîte')
      const names = own.map((s) => settingName(s))
      const last = Math.max(0, ...names.map((n) => Number(n.match(/\d+$/)?.[0] ?? 0)))
      for (let n = 1; n < last; n += 1) if (!names.includes(`Rapport ${n}`)) add(kind, `Rapport ${n}`)
    } else if (kind === 'fuel') {
      if (own.length === 0) add(kind, NAMES[kind], 'la voiture ne donne pas ses limites')
    } else if (!AXLED.includes(kind)) {
      if (own.length === 0) add(kind, NAMES[kind])
    } else if (own.length === 0) add(kind, `${NAMES[kind]} avant et arrière`)
    // Un aileron dont on ignore la place peut être celui qui semble manquer.
    else if (own.every((s) => s.axle))
      for (const axle of ['front', 'rear'] as const) if (!own.some((s) => s.axle === axle)) add(kind, NAMES[kind] + axleName(axle))
  }
  return [...out.values()]
}

export const valuesOf = (settings: Setting[]) => {
  const map = new Map(settings.map((s) => [s.id, s.value]))
  return (id: string) => map.get(id)
}

/** Déplace un réglage d'un cran sans sortir de ses limites. */
export function stepped(s: Setting, value: number, steps: number): number {
  const next = value + steps * (s.range?.step ?? 1)
  if (!s.range) return next
  const { min, max, step } = s.range
  if (value < min || value > max) return Math.min(max, Math.max(min, next))
  // Le maximum d'un mod ne tombe pas toujours sur un cran.
  const top = max - ((max - value) % step)
  const low = min + ((value - min) % step)
  return Math.min(top, Math.max(low, next))
}

/** Valeur réelle, par exemple des litres, d'une valeur du fichier. */
export const real = ({ scale }: Setting, value: number) => (scale ? scale.offset + value * scale.factor : value)

/** Première valeur permise qui atteint `wanted` en réel. `null` sans limites. */
export function atLeast(s: Setting, wanted: number): number | null {
  if (!s.range) return null
  const { min, max, step } = s.range
  const raw = s.scale ? (wanted - s.scale.offset) / s.scale.factor : wanted
  return Math.min(max, min + Math.max(0, Math.ceil((raw - min) / step - 1e-6)) * step)
}

type Effect = [title: string, why: string, cost: string]

/** Pourquoi un réglage aide, et ce qu'il coûte. Clé : type, essieu, sens. */
const EFFECTS: Record<string, Effect> = {
  'anti_roll.front.down': ['Barre avant plus souple', 'Le pneu avant extérieur est moins surchargé en virage : l’avant accroche mieux.', 'Un peu plus de roulis, direction moins vive.'],
  'anti_roll.front.up': ['Barre avant plus ferme', 'L’avant prend plus de charge en virage, ce qui calme l’arrière.', 'Un peu plus de sous-virage dans les virages lents.'],
  'anti_roll.rear.down': ['Barre arrière plus souple', 'Les pneus arrière partagent mieux la charge : l’arrière tient mieux, surtout à la remise des gaz.', 'La voiture pivote un peu moins.'],
  'anti_roll.rear.up': ['Barre arrière plus ferme', 'L’arrière prend plus de charge en virage : la voiture pivote mieux et l’avant glisse moins.', 'Arrière plus nerveux à la remise des gaz.'],
  'spring.front.down': ['Ressorts avant plus souples', 'L’avant s’écrase mieux sur la route et garde plus d’adhérence.', 'Plus de plongée au freinage, attention à la hauteur.'],
  'spring.front.up': ['Ressorts avant plus fermes', 'La voiture plonge moins au freinage et reste plus stable.', 'Moins d’adhérence de l’avant dans les virages lents.'],
  'spring.rear.up': ['Ressorts arrière plus fermes', 'L’arrière s’écrase moins à l’accélération et à haute vitesse.', 'Moins de motricité, arrière plus nerveux.'],
  'ride_height.front.up': ['Avant plus haut', 'Le fond et la suspension avant ont plus de marge avant de toucher.', 'Moins d’appui à l’avant, un peu plus de sous-virage.'],
  'ride_height.rear.up': ['Arrière plus haut', 'Le fond et la suspension arrière ont plus de marge avant de toucher.', 'Arrière plus léger, moins stable au freinage.'],
  'spring.rear.down': ['Ressorts arrière plus souples', 'L’arrière garde mieux le contact quand tu remets les gaz.', 'L’arrière s’écrase plus à l’accélération.'],
  'slow_bump.front.down': ['Compression lente avant réduite', 'L’avant se charge plus en douceur quand tu entres dans le virage.', 'Réponse un peu plus molle.'],
  'slow_bump.rear.down': ['Compression lente arrière réduite', 'L’arrière se charge plus en douceur à la remise des gaz.', 'Un peu plus de mouvement de caisse.'],
  'slow_rebound.front.up': ['Détente lente avant plus ferme', 'L’avant reste chargé plus longtemps quand tu accélères.', 'Trop ferme, l’avant peut sautiller sur les bosses.'],
  'slow_rebound.rear.down': ['Détente lente arrière réduite', 'L’arrière se déleste moins brutalement au freinage.', 'Un peu plus de mouvement de caisse.'],
  'diff_power..down': ['Différentiel plus ouvert à l’accélération', 'Les deux roues arrière sont moins liées : la voiture tourne mieux quand tu accélères et décroche moins d’un coup.', 'La roue intérieure peut patiner dans les virages lents.'],
  'diff_power..up': ['Différentiel plus fermé à l’accélération', 'La roue intérieure patine moins, la puissance passe mieux.', 'Un peu plus de sous-virage à l’accélération.'],
  'diff_coast..down': ['Différentiel plus ouvert au lever de pied', 'La voiture pivote plus facilement à l’entrée du virage.', 'Arrière un peu moins stable au freinage.'],
  'diff_coast..up': ['Différentiel plus fermé au lever de pied', 'L’arrière est plus stable au freinage et à l’entrée.', 'La voiture tourne un peu moins bien à l’entrée.'],
  'wing.front.up': ['Plus d’aileron avant', 'Plus d’appui sur l’avant dans les virages rapides.', 'Arrière plus léger à haute vitesse.'],
  'wing.front.down': ['Moins d’aileron avant', 'L’équilibre passe vers l’arrière, plus stable dans les virages rapides.', 'Un peu moins de mordant à l’avant.'],
  'wing.rear.up': ['Plus d’aileron arrière', 'Plus d’appui sur l’arrière dans les virages rapides.', 'Un peu moins de vitesse en ligne droite.'],
  'wing.rear.down': ['Moins d’aileron arrière', 'L’équilibre passe vers l’avant et la voiture va plus vite en ligne droite.', 'Arrière plus léger dans les virages rapides.'],
  'brake_bias..down': ['Freinage plus vers l’arrière', 'Les pneus avant freinent moins et gardent de l’adhérence pour tourner.', 'Arrière moins stable au gros freinage.'],
  'brake_bias..up': ['Freinage plus vers l’avant', 'L’arrière reste en ligne au freinage.', 'Les roues avant bloquent plus facilement.'],
  'brake_power..down': ['Freins moins puissants', 'Les roues bloquent moins facilement.', 'Il faut appuyer plus fort pour freiner autant.'],
  'pressure.front.down': ['Pneus avant moins gonflés', 'À chaud, ils dépassent leur pression idéale. Moins gonflés, ils accrochent mieux.', 'Direction un peu moins vive.'],
  'pressure.front.up': ['Pneus avant plus gonflés', 'À chaud, ils n’atteignent pas leur pression idéale.', 'Ils chauffent un peu moins.'],
  'pressure.rear.down': ['Pneus arrière moins gonflés', 'À chaud, ils dépassent leur pression idéale. Moins gonflés, ils accrochent mieux.', 'Arrière un peu moins précis.'],
  'pressure.rear.up': ['Pneus arrière plus gonflés', 'À chaud, ils n’atteignent pas leur pression idéale.', 'Ils chauffent un peu moins.'],
  'camber.front.up': ['Moins de carrossage avant', 'L’intérieur des pneus avant chauffe beaucoup plus que l’extérieur : la gomme travaille mal.', 'Un peu moins d’adhérence en plein virage.'],
  'camber.front.down': ['Plus de carrossage avant', 'L’extérieur des pneus avant travaille trop en virage.', 'Freinage en ligne droite un peu moins bon.'],
  'camber.rear.up': ['Moins de carrossage arrière', 'L’intérieur des pneus arrière chauffe beaucoup plus que l’extérieur : la gomme travaille mal.', 'Un peu moins d’adhérence en plein virage.'],
  'camber.rear.down': ['Plus de carrossage arrière', 'L’extérieur des pneus arrière travaille trop en virage.', 'Un peu moins de motricité en ligne droite.'],
}

export function effect({ kind, axle, up }: Move): { title: string; why: string; cost: string } {
  const found = EFFECTS[`${kind}.${axle ?? ''}.${up ? 'up' : 'down'}`]
    // Sur une quatre roues motrices, le conseil vise le différentiel arrière.
    ?? EFFECTS[`${kind}..${up ? 'up' : 'down'}`]
  const [title, why, cost] = found ?? [`${NAMES[kind]}${axleName(axle)} : ${up ? 'plus' : 'moins'}`, '', '']
  return { title, why, cost }
}

export function target({ reason, corners }: Advice, all: Corner[]): string {
  if (reason.type === 'pressure')
    return `${amount('pressure', reason.hot)} à chaud pour ${inUnit('pressure', reason.ideal)} visés`
  if (reason.type === 'camber')
    return `${tempGap(reason.spread)} d’écart entre l’intérieur et l’extérieur`
  const names = corners.map((n) => all.find((c) => c.number === n)).filter((c) => c !== undefined).map(cornerName)
  const shown = names.slice(0, 4).join(', ')
  if (reason.type === 'slip') {
    const what = reason.kind === 'lock' ? 'roues bloquées' : 'patinage'
    return `${what} à l’${reason.axle === 'front' ? 'avant' : 'arrière'}, ${shown}`
  }
  if (reason.type === 'contact') {
    const what = reason.kind === 'floor' ? 'châssis au sol' : 'suspension en butée'
    return `${what} à l’${reason.axle === 'front' ? 'avant' : 'arrière'}, ${shown || 'hors virage'}`
  }
  return names.length > 4 ? `${shown} et ${names.length - 4} autres` : shown
}

export const sameSetup = (a: SetupRef | null, b: SetupRef | null) =>
  a?.name === b?.name && a?.track === b?.track

/** « stint-01 » → « stint-02 », en sautant les noms déjà pris. */
export function nextName({ files, track, active }: Garage): string {
  const taken = new Set(files.filter((f) => f.track === track).map((f) => f.name.toLowerCase()))
  // « last » est le fichier que le jeu réécrit : on n'en garde pas le nom.
  const base = !active || active.name.toLowerCase() === 'last' ? 'stint-00' : active.name
  const [, stem, digits] = base.match(/^(.*?)(\d+)$/) ?? [null, `${base}-`, '1']
  for (let n = Number(digits) + 1; ; n += 1) {
    const name = stem + String(n).padStart(Math.max(2, digits!.length), '0')
    if (!taken.has(name.toLowerCase())) return name
  }
}
