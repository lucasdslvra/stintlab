import type { Behaviour, Corner, Defect, LapStatus, Phase, Section, SessionKind } from './api'

export const DATE = new Intl.DateTimeFormat('fr-FR', { dateStyle: 'medium', timeStyle: 'short' })

const DAY = new Intl.DateTimeFormat('fr-FR', { day: 'numeric', month: 'short' })
export const day = (seconds: number) => DAY.format(seconds * 1000)

/** Nombre à la française : virgule et vrai signe moins. */
export const num = (value: number, digits = 0) =>
  // Un petit écart négatif s'arrondit à 0, pas à « −0 ».
  (Number(value.toFixed(digits)) + 0)
    .toLocaleString('fr-FR', { minimumFractionDigits: digits, maximumFractionDigits: digits })
    .replace('-', '−')

/** 109871 → « 1:49,871 » */
export function lapTime(ms: number): string {
  const total = Math.max(0, Math.round(ms))
  const seconds = String(Math.floor(total / 1000) % 60).padStart(2, '0')
  return `${Math.floor(total / 60_000)}:${seconds},${String(total % 1000).padStart(3, '0')}`
}

/** 38204 → « 38,204 » */
export const seconds = (ms: number) => num(ms / 1000, 3)

export function delta(ms: number): string {
  return (ms > 0 ? '+' : '') + seconds(ms)
}

export function gear(value: number): string {
  return value < 0 ? 'R' : value === 0 ? 'N' : String(value)
}

export const LAP_STATUS: Record<LapStatus, { label: string; className: string }> = {
  valid: { label: 'Valide', className: 'bg-ink text-white' },
  warm_up: { label: 'Chauffe', className: '' },
  out_lap: { label: 'Sortie des stands', className: '' },
  in_lap: { label: 'Passage aux stands', className: '' },
  standing_start: { label: 'Départ arrêté', className: '' },
  partial: { label: 'Tour incomplet', className: '' },
  slow: { label: 'Trop lent, ignoré', className: 'bg-[#f8d9d6] text-[#7d1610]' },
  off_track: { label: 'Sortie de piste, ignoré', className: 'bg-[#f8d9d6] text-[#7d1610]' },
}

export const SESSION_KIND: Record<SessionKind, string> = {
  unknown: 'Séance inconnue',
  practice: 'Libre',
  qualify: 'Qualif',
  race: 'Course',
  hotlap: 'Hotlap',
  time_attack: 'Time attack',
  drift: 'Drift',
  drag: 'Drag',
}

/** Nom du virage à cet endroit du tour. Une portion peut traverser la ligne. */
export function sectionAt(sections: Section[], pos: number): string | null {
  if (sections.length === 0) return null
  const here = sections.find(({ start, end }) =>
    start <= end ? pos >= start && pos <= end : pos >= start || pos <= end,
  )
  return here?.name ?? 'Ligne droite'
}

export const PHASE: Record<Phase, string> = {
  braking: 'Freinage',
  entry: 'Entrée',
  middle: 'Milieu',
  exit: 'Sortie',
}

export const BEHAVIOUR: Record<Behaviour, string> = {
  understeer: 'Sous-virage',
  oversteer: 'Survirage',
}

const WHERE: Record<Phase, string> = {
  braking: 'au freinage',
  entry: 'à l’entrée',
  middle: 'au milieu',
  exit: 'en sortie',
}

export const cornerName = (corner: Corner) => corner.name ?? `Virage ${corner.number}`

/** Défauts qui reviennent assez souvent pour viser la voiture. */
export const setupDefects = (corners: Corner[]) =>
  corners.filter((c): c is Corner & { defect: Defect } => c.defect?.origin === 'setup')

/** Le défaut le plus répandu, en une phrase. */
export function headline(corners: Corner[]): string {
  const groups = new Map<string, { defect: Defect; count: number; loss: number }>()
  for (const { defect, loss_ms } of setupDefects(corners)) {
    const key = `${defect.behaviour} ${defect.phase}`
    const group = groups.get(key) ?? { defect, count: 0, loss: 0 }
    group.count += 1
    group.loss += loss_ms
    groups.set(key, group)
  }
  const [top] = [...groups.values()].sort((a, b) => b.count - a.count || b.loss - a.loss)
  if (!top) return 'Rien ne ressort côté voiture.'
  const end = top.defect.behaviour === 'understeer' ? 'L’avant' : 'L’arrière'
  return `${end} glisse ${WHERE[top.defect.phase]} ${top.count > 1 ? `de ${top.count} virages` : 'd’un virage'}.`
}

/** Ce que dit la mesure pour une phase. `excess` : 0,2 = 20 % de volant en trop. */
export function describePhase(excess: number | null): string {
  if (excess === null) return 'Pas assez d’appui pour juger.'
  const percent = num(Math.abs(excess) * 100)
  if (excess >= 0.15) return `L’avant glisse, tu braques ${percent}\u00a0% de plus que nécessaire.`
  if (excess <= -0.15) return `L’arrière glisse, tu braques ${percent}\u00a0% de moins que prévu.`
  return 'La voiture suit bien le volant.'
}
