// Le dessin d'une touche, en 144 x 144.

/** Nom affiché quand la question n'a pas de valeur à montrer. */
const LABELS = {
  summary: 'Résumé',
  last_lap: 'Dernier',
  best_lap: 'Meilleur',
  losing: 'Je perds où',
  tyres: 'Pneus',
  fuel: 'Essence',
  finish: 'Je finis ?',
  left: 'Reste',
  place: 'Position',
  gaps: 'Écarts',
  stop: 'Arrêt',
  window: 'Undercut',
  brakes: 'Freins',
  track: 'Piste',
  trial: 'Stint',
  repeat: 'Répète',
  hush: 'Tais-toi',
  mark: 'Marquer',
}
const NORMAL = { ground: '#131517', ink: '#e8eaec', soft: '#9ba3ab', icon: '#8db8f2' }
const ALERT = { ground: '#3a2d16', ink: '#f0b75c', soft: '#f0b75c', icon: '#f0b75c' }
const GOOD = { ground: '#17332a', ink: '#6fd3a1', soft: '#6fd3a1', icon: '#6fd3a1' }
const OFF = { ground: '#131517', ink: '#6d767f', soft: '#6d767f', icon: '#6d767f' }

const clean = (text) => text.replace(/[&<>]/g, (c) => ({ '&': '&amp;', '<': '&lt;', '>': '&gt;' })[c])

/** Couleurs selon la réponse. `flash` : celles d'un temps sur deux, si elle clignote. */
const TONES = {
  plain: { still: NORMAL },
  alert: { still: ALERT },
  alert_now: { still: ALERT, flash: invert(ALERT) },
  good: { still: GOOD },
  good_now: { still: GOOD, flash: invert(GOOD) },
}
function invert({ ground, ink }) {
  return { ground: ink, ink: ground, soft: ground, icon: ground }
}

/** Une ligne centrée, réduite si elle est trop longue pour la touche. */
function line(text, y, size, color, bold) {
  // Largeur approximative en Arial, pour une taille de 1.
  const width = [...text].reduce((sum, c) => sum + (' /,.:|’'.includes(c) ? 0.3 : 0.6), 0)
  const fit = Math.min(size, Math.floor(132 / width))
  const weight = bold ? ' font-weight="bold"' : ''
  return `<text x="72" y="${y}" font-family="Arial" font-size="${fit}"${weight} text-anchor="middle" fill="${color}">${clean(text)}</text>`
}

/**
 * `icon` : le contenu du fichier SVG de la question.
 * `face` : ce que StintLab sait répondre, s'il le sait.
 * `online` : StintLab est ouvert.
 * `lit` : le temps clair du clignotement.
 */
export function drawKey(question, icon, face, online, lit = false) {
  const { still, flash } = online ? (TONES[face?.tone] ?? TONES.plain) : { still: OFF }
  const colors = (lit && flash) || still
  const shape = icon.slice(icon.indexOf('>') + 1, icon.lastIndexOf('</svg>')).replaceAll('#FFFFFF', colors.icon)
  const value = online && face?.value
  const body = value
    ? `<g transform="translate(54 8) scale(1.5)">${shape}</g>` +
      line(value, 92, 46, colors.ink, true) +
      line(face.note, 126, 23, colors.soft)
    : `<g transform="translate(36 14) scale(3)">${shape}</g>` +
      line((online && face?.note) || LABELS[question], 124, 23, colors.ink)
  return `<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 144 144" width="144" height="144"><rect width="144" height="144" fill="${colors.ground}"/>${body}</svg>`
}
