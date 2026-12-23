import type { Corner, Feeling } from '../api'
import { BEHAVIOUR, cornerName, describePhase, num, PHASE } from '../format'
import { Figure } from './Gauges'
import { inUnit, unit } from '../units'

const FEELINGS: [Feeling, string][] = [
  ['front_slides', 'L’avant glisse'],
  ['rear_slides', 'L’arrière glisse'],
  ['locks_up', 'Bloque au freinage'],
  ['spins', 'Patine'],
  ['nothing', 'Rien de spécial'],
]
const CONFIDENCE = {
  low: { label: 'Basse', width: '30%' },
  medium: { label: 'Moyenne', width: '64%' },
  high: { label: 'Haute', width: '92%' },
}
const ORIGIN = {
  setup: 'Ça vient sans doute du setup',
  driver: 'Ça vient plutôt du pilotage',
  unknown: 'Trop tôt pour trancher',
}

interface Props {
  corner: Corner
  /** Place du tour choisi parmi les tours valides. */
  lapIndex: number
  lapCount: number
  balanceKnown: boolean
  feeling: Feeling | undefined
  onFeeling: (value: Feeling | null) => void
}

export function CornerDetail({ corner, lapIndex, lapCount, balanceKnown, feeling, onFeeling }: Props) {
  const { defect, passes } = corner
  const pass = passes[lapIndex]
  const best = passes.reduce((a, b) => (b.time_ms < a.time_ms ? b : a), passes[0]!)
  return (
    <>
      <div>
        <div className="flex items-center justify-between gap-3">
          <span className="hint">
            Virage {corner.number}, à {corner.side === 'left' ? 'gauche' : 'droite'}
          </span>
          <span className={`tag ${defect?.origin === 'setup' ? 'bg-accent' : ''}`}>
            {defect ? BEHAVIOUR[defect.behaviour] : 'Rien à signaler'}
          </span>
        </div>
        <h2 className="mt-1 text-[32px] leading-tight font-extrabold [font-stretch:88%]">
          {cornerName(corner)}
        </h2>
      </div>
      <div className="flex flex-wrap gap-x-7 gap-y-3">
        <Figure label="Vitesse mini" value={pass ? inUnit('speed', pass.min_speed) : '–'} unit={unit('speed')} />
        <Figure label="Meilleur passage" value={inUnit('speed', best.min_speed)} unit={unit('speed')} />
        <Figure label="Perdu" value={pass ? num(pass.loss_ms / 1000, 2) : '–'} unit="s" />
      </div>
      {balanceKnown ? (
        <ol>
          {corner.phases.map(({ phase, excess }) => (
            <li
              key={phase}
              className={`grid grid-cols-[84px_minmax(0,1fr)] gap-2.5 border-t-2 border-ink px-2 py-2.5 ${phase === defect?.phase ? 'bg-accent' : ''}`}
            >
              <b>{PHASE[phase]}</b>
              <span>{describePhase(excess)}</span>
            </li>
          ))}
        </ol>
      ) : (
        <p>Le volant n’a pas pu être comparé à la trajectoire : l’équilibre de la voiture est inconnu.</p>
      )}
      {defect && (
        <div>
          <div className="line">
            <b>{ORIGIN[defect.origin]}</b>
            <span className="hint">
              Présent dans {defect.laps} {defect.laps > 1 ? 'tours' : 'tour'} sur {lapCount}
            </span>
          </div>
          <div className="line">
            <span>Confiance</span>
            <span className="flex items-center gap-3">
              <span className="block h-3 w-28 bg-white" aria-hidden>
                <span className="block h-full bg-ink" style={{ width: CONFIDENCE[defect.confidence].width }} />
              </span>
              <b>{CONFIDENCE[defect.confidence].label}</b>
            </span>
          </div>
        </div>
      )}
      <div className="flex flex-col gap-2.5">
        <h3 className="text-[17px] font-bold">Et toi, tu as senti quoi ici ?</h3>
        <div className="flex flex-wrap gap-2">
          {FEELINGS.map(([value, label]) => (
            <button
              key={value}
              className="chip"
              aria-pressed={feeling === value}
              onClick={() => onFeeling(feeling === value ? null : value)}
            >
              {label}
            </button>
          ))}
        </div>
        <p className="hint" aria-live="polite">
          {verdict(corner, feeling)}
        </p>
      </div>
    </>
  )
}

function verdict({ defect }: Corner, feeling: Feeling | undefined): string {
  if (!feeling) return 'Facultatif. Ta réponse servira à confirmer ou à nuancer les conseils.'
  if (!defect) return 'Noté pour ce virage.'
  const same = defect.behaviour === 'understeer' ? 'front_slides' : 'rear_slides'
  return feeling === same ? 'Ton ressenti confirme la mesure.' : 'La mesure dit autre chose. C’est noté.'
}
