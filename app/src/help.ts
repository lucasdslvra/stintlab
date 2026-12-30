import type { Axle, Kind } from './api'
import type { Difference } from './setup'

type Trade = [gain: string, cost: string]

export interface Help {
  what: string
  up: Trade
  down: Trade
  /** Quand « augmenter » ne veut rien dire pour ce réglage. */
  labels?: [up: string, down: string]
}

interface Plain {
  what: string
}

const GEAR_LABELS: [string, string] = ['Plus court (chiffre plus grand)', 'Plus long (chiffre plus petit)']

/** Une clé avec essieu passe avant la clé seule. */
const HELP: Partial<Record<Kind | `${Kind}.${Axle}`, Help | Plain>> = {
  compound: {
    what: 'Le mélange de gomme. Une gomme tendre accroche plus et s’use plus vite. Une gomme dure tient plus longtemps mais chauffe moins vite.',
  },
  pressure: {
    what: 'La pression des pneus à froid. Elle monte en roulant : c’est la pression à chaud qui compte.',
    up: ['Pneu plus précis, qui chauffe un peu moins.', 'Moins d’adhérence si tu dépasses la pression idéale à chaud.'],
    down: ['Plus de surface au sol, le pneu chauffe plus vite.', 'Pneu plus mou, qui peut surchauffer.'],
  },
  camber: {
    what: 'L’inclinaison des roues. Négatif, le haut de la roue penche vers la voiture pour compenser le roulis en virage.',
    labels: ['Vers 0 (moins de carrossage)', 'Plus négatif (plus de carrossage)'],
    up: ['Meilleur freinage et meilleure motricité en ligne droite, usure plus régulière.', 'Moins d’adhérence en plein virage.'],
    down: ['Plus d’adhérence en plein virage.', 'L’intérieur du pneu chauffe et s’use plus, freinage un peu moins bon.'],
  },
  'toe.front': {
    what: 'L’angle des roues avant vues de dessus. Ouvertes, la voiture répond plus vite au volant. Pincées, elle est plus stable en ligne droite. Trop d’angle dans un sens ou dans l’autre fait chauffer les pneus et freine la voiture.',
  },
  'toe.rear': {
    what: 'L’angle des roues arrière vues de dessus. Pincées, l’arrière est plus stable à l’accélération. Ouvertes, la voiture pivote mieux mais devient vite délicate. Trop d’angle fait chauffer les pneus.',
  },
  'anti_roll.front': {
    what: 'Elle relie les deux roues avant et limite le roulis.',
    up: ['Voiture plus vive au volant, arrière plus stable.', 'Plus de sous-virage.'],
    down: ['Plus d’adhérence à l’avant en virage.', 'Plus de roulis, réponse un peu plus lente.'],
  },
  'anti_roll.rear': {
    what: 'Elle relie les deux roues arrière et limite le roulis.',
    up: ['La voiture pivote mieux, moins de sous-virage.', 'Arrière plus nerveux, moins de motricité.'],
    down: ['Plus d’adhérence et de motricité à l’arrière.', 'Plus de sous-virage.'],
  },
  'spring.front': {
    what: 'La raideur des ressorts avant : ce qui porte la voiture.',
    up: ['Voiture plus stable sur ses appuis, l’avant plonge moins au freinage.', 'Moins d’adhérence à l’avant, bosses et vibreurs plus durs.'],
    down: ['Plus d’adhérence à l’avant, bosses mieux avalées.', 'L’avant plonge plus et peut toucher la piste.'],
  },
  'spring.rear': {
    what: 'La raideur des ressorts arrière : ce qui porte la voiture.',
    up: ['La voiture pivote mieux, l’arrière s’écrase moins à l’accélération.', 'Moins de motricité, arrière plus nerveux.'],
    down: ['Plus de motricité et de stabilité.', 'Plus de sous-virage, l’arrière s’écrase plus.'],
  },
  'ride_height.front': {
    what: 'La hauteur de l’avant de la voiture.',
    up: ['Le fond touche moins la piste, l’arrière gagne en stabilité.', 'Moins d’appui à l’avant, centre de gravité plus haut.'],
    down: ['Plus d’appui et de mordant à l’avant.', 'Le fond peut toucher la piste.'],
  },
  'ride_height.rear': {
    what: 'La hauteur de l’arrière de la voiture.',
    up: ['Plus de mordant à l’avant, la voiture pivote mieux.', 'Arrière plus léger, moins stable au freinage.'],
    down: ['Arrière plus stable.', 'Plus de sous-virage, le fond peut toucher la piste.'],
  },
  packer: {
    what: 'La course libre de la suspension avant qu’elle arrive sur sa butée.',
    up: ['La suspension travaille plus longtemps, bosses mieux avalées.', 'La voiture descend plus bas à haute vitesse.'],
    down: ['Hauteur mieux tenue à haute vitesse, l’appui reste constant.', 'La voiture devient brusque quand elle touche la butée.'],
  },
  bump_stop: {
    what: 'La raideur des butées, qui arrêtent la suspension en fin de course.',
    up: ['La voiture ne s’écrase plus en fin de course.', 'Perte d’adhérence brusque quand la butée est touchée.'],
    down: ['Fin de course plus douce.', 'Le fond peut toucher la piste.'],
  },
  slow_bump: {
    what: 'Il freine l’écrasement de la suspension au freinage, au volant et à l’accélération.',
    up: ['Réponse plus rapide, transferts de poids mieux tenus.', 'Moins d’adhérence au moment où le poids arrive.'],
    down: ['Le poids arrive plus doucement, plus d’adhérence.', 'Réponse plus molle.'],
  },
  fast_bump: {
    what: 'Il freine l’écrasement de la suspension sur les bosses et les vibreurs.',
    up: ['Caisse mieux tenue sur les grosses bosses.', 'La roue rebondit sur les vibreurs.'],
    down: ['La roue suit mieux les bosses et les vibreurs.', 'La caisse bouge plus.'],
  },
  slow_rebound: {
    what: 'Il freine le retour de la suspension quand le poids s’en va.',
    up: ['Caisse mieux tenue, voiture plus posée.', 'La roue allégée peut décoller du sol et perdre de l’adhérence.'],
    down: ['La roue garde mieux le contact avec la piste.', 'La caisse bouge plus d’un appui à l’autre.'],
  },
  fast_rebound: {
    what: 'Il freine le retour de la suspension après une bosse ou un vibreur.',
    up: ['Moins de rebond après une bosse.', 'Sur des bosses qui se suivent, la suspension reste écrasée.'],
    down: ['La roue retrouve vite le sol.', 'La voiture peut rebondir.'],
  },
  diff_power: {
    what: 'À quel point les deux roues motrices sont liées à l’accélération.',
    up: ['La roue intérieure patine moins, meilleure motricité en sortie.', 'Plus de sous-virage à l’accélération, et un survirage plus soudain si les deux roues lâchent.'],
    down: ['La voiture tourne mieux à l’accélération.', 'La roue intérieure patine plus facilement.'],
  },
  diff_coast: {
    what: 'À quel point les deux roues motrices sont liées quand tu lèves le pied.',
    up: ['Arrière plus stable au freinage et à l’entrée.', 'La voiture tourne moins bien à l’entrée.'],
    down: ['La voiture pivote mieux à l’entrée.', 'Arrière moins stable au freinage.'],
  },
  diff_preload: {
    what: 'Le lien permanent entre les deux roues motrices, même sans accélérer ni freiner.',
    up: ['Voiture plus stable entre le frein et les gaz.', 'Plus de sous-virage dans les virages lents.'],
    down: ['La voiture pivote mieux dans les virages lents.', 'Moins stable au moment de lever ou de remettre les gaz.'],
  },
  wing: {
    what: 'Un appui aérodynamique : plus tu roules vite, plus il compte.',
    up: ['Plus d’adhérence dans les virages rapides.', 'Moins de vitesse en ligne droite.'],
    down: ['Plus de vitesse en ligne droite.', 'Moins d’adhérence dans les virages rapides.'],
  },
  'wing.front': {
    what: 'L’appui sur l’avant : plus tu roules vite, plus il compte.',
    up: ['Moins de sous-virage dans les virages rapides.', 'Arrière plus léger à haute vitesse.'],
    down: ['Voiture plus stable à haute vitesse.', 'Plus de sous-virage dans les virages rapides.'],
  },
  'wing.rear': {
    what: 'L’appui sur l’arrière : plus tu roules vite, plus il compte.',
    up: ['Arrière plus stable dans les virages rapides et au gros freinage.', 'Moins de vitesse en ligne droite, un peu plus de sous-virage.'],
    down: ['Plus de vitesse en ligne droite.', 'Arrière plus léger dans les virages rapides.'],
  },
  brake_bias: {
    what: 'La part du freinage envoyée sur les roues avant.',
    up: ['Voiture stable au freinage.', 'Les roues avant bloquent plus tôt, la voiture tourne mal en freinant.'],
    down: ['La voiture tourne mieux en freinant.', 'Les roues arrière peuvent bloquer et faire partir la voiture.'],
  },
  brake_power: {
    what: 'La force de freinage quand tu appuies à fond.',
    up: ['Freinage plus fort.', 'Les roues bloquent plus facilement.'],
    down: ['Les roues bloquent moins, freinage plus facile à doser.', 'Distances plus longues si tu descends trop.'],
  },
  fuel: {
    what: 'L’essence au départ. Un litre pèse environ 0,75 kg.',
    up: ['Tu roules plus longtemps.', 'Voiture plus lourde, plus lente, qui use plus ses pneus.'],
    down: ['Voiture plus légère, plus rapide.', 'Moins de tours avant la panne.'],
  },
  gear: {
    what: 'La longueur de ce rapport. Le but est de rester dans la plage où le moteur pousse, surtout en sortie de virage.',
    labels: GEAR_LABELS,
    up: ['Meilleure accélération dans ce rapport.', 'Tu arrives plus vite au rupteur.'],
    down: ['Plus de vitesse dans ce rapport.', 'Accélération plus molle.'],
  },
  final_gear: {
    what: 'Il change la longueur de tous les rapports d’un coup.',
    labels: GEAR_LABELS,
    up: ['Meilleure accélération partout.', 'Moins de vitesse maxi, rupteur atteint plus tôt.'],
    down: ['Plus de vitesse maxi.', 'Accélération plus molle.'],
  },
  abs: {
    what: 'L’aide qui empêche les roues de bloquer au freinage. Selon la voiture, le chiffre 1 est l’aide la plus forte ou la plus faible : essaie-la avant de t’y fier.',
  },
  traction_control: {
    what: 'L’aide qui coupe les gaz quand les roues motrices patinent. Trop d’aide freine la voiture en sortie de virage. Selon la voiture, le chiffre 1 est l’aide la plus forte ou la plus faible.',
  },
  other: {
    what: 'Un réglage propre à cette voiture. StintLab connaît ses limites, mais pas son effet : il ne donnera pas de conseil dessus.',
  },
  engine_limiter: {
    what: 'La puissance que le moteur a le droit de donner.',
    up: ['Plus de puissance.', 'Plus d’essence consommée.'],
    down: ['Moins d’essence consommée, moteur ménagé.', 'Moins de puissance.'],
  },
}

export const helpFor = (kind: Kind, axle: Axle | null): Help | Plain | null =>
  (axle && HELP[`${kind}.${axle}`]) || HELP[kind] || null

export const hasTrade = (help: Help | Plain | null): help is Help => help !== null && 'up' in help

/** Ce qu'un changement devrait apporter et coûter. `null` si le sens est inconnu. */
export function probable({ kind, move }: Difference): { gain: string; cost: string } | null {
  const help = helpFor(kind, move.axle)
  if (!hasTrade(help)) return null
  const [gain, cost] = move.up ? help.up : help.down
  return { gain, cost }
}
