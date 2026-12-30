/** Le type d'un pneu. Le jeu ne donne que le nom choisi par l'auteur de la voiture. */
export type Gum = 'soft' | 'medium' | 'hard' | 'inter' | 'wet' | 'semi' | 'road' | 'slick' | 'other'

export const GUMS: Record<Gum, { name: string; color: string; tread: 'slick' | 'semi' | 'wet' }> = {
  soft: { name: 'Tendre', color: '#e5443c', tread: 'slick' },
  medium: { name: 'Medium', color: '#efc02f', tread: 'slick' },
  hard: { name: 'Dur', color: '#f0f2f4', tread: 'slick' },
  inter: { name: 'Intermédiaire', color: '#44b26b', tread: 'wet' },
  wet: { name: 'Pluie', color: '#3f8ae6', tread: 'wet' },
  semi: { name: 'Semi-slick', color: '#a9b0b7', tread: 'semi' },
  road: { name: 'Route', color: '#a9b0b7', tread: 'wet' },
  slick: { name: 'Slick', color: '#a9b0b7', tread: 'slick' },
  other: { name: 'Type inconnu', color: '#a9b0b7', tread: 'slick' },
}

const WORDS: [Gum, string][] = [
  ['inter', 'inters?|intermediates?|intermediaires?'],
  ['wet', 'wets?|rain|pluie'],
  ['soft', '(hyper|ultra|super)?[ -]?softs?|tendres?'],
  ['medium', 'mediums?'],
  ['hard', '(super)?[ -]?hards?|durs?'],
]

/** Le type, seulement si un mot entier du nom le dit. Sinon on ne devine rien. */
export function gumOf(name: string): Gum {
  const plain = name.toLowerCase().normalize('NFD').replace(/[\u0300-\u036f]/g, '')
  const has = (words: string) => new RegExp(`(^|[^a-z])(${words})(?![a-z])`).test(plain)
  if (has('semi[ -]?slicks?')) return 'semi'
  const found = WORDS.filter(([, words]) => has(words))
  // Deux types dans le même nom : on ne tranche pas.
  if (found.length > 1) return 'other'
  if (found[0]) return found[0][0]
  if (has('street|road|route')) return 'road'
  return has('slicks?') ? 'slick' : 'other'
}

const KEY = 'gums'

function kept(): Record<string, unknown> {
  try {
    const all = JSON.parse(localStorage.getItem(KEY) ?? '{}')
    return all !== null && typeof all === 'object' ? all : {}
  } catch {
    return {}
  }
}

/** Le type que le pilote a donné à ce nom de pneu, `null` s'il n'a rien choisi. */
export function chosenGum(name: string): Gum | null {
  const gum = new Map(Object.entries(kept())).get(name)
  return typeof gum === 'string' && gum in GUMS ? (gum as Gum) : null
}

export function chooseGum(name: string, gum: Gum | null) {
  const all = new Map(Object.entries(kept()))
  if (gum) all.set(name, gum)
  else all.delete(name)
  localStorage.setItem(KEY, JSON.stringify(Object.fromEntries(all)))
}
