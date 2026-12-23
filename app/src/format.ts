import type { LapStatus, Section, SessionKind } from './api'

/** Nombre à la française : virgule et vrai signe moins. */
export const num = (value: number, digits = 0) =>
  value.toLocaleString('fr-FR', { minimumFractionDigits: digits, maximumFractionDigits: digits })
    .replace('-', '−')

/** 109871 → « 1:49,871 » */
export function lapTime(ms: number): string {
  const total = Math.max(0, Math.round(ms))
  const seconds = String(Math.floor(total / 1000) % 60).padStart(2, '0')
  return `${Math.floor(total / 60_000)}:${seconds},${String(total % 1000).padStart(3, '0')}`
}

/** 38204 → « 38,204 » */
export const seconds = (ms: number) => num(ms / 1000, 3)

export function delta(ms: number): string {
  return (ms > 0 ? '+' : '') + seconds(ms)
}

export function gear(value: number): string {
  return value < 0 ? 'R' : value === 0 ? 'N' : String(value)
}

export const LAP_STATUS: Record<LapStatus, { label: string; className: string }> = {
  valid: { label: 'Valide', className: 'bg-ink text-white' },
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
