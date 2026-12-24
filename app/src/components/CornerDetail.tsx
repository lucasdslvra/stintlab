import type { Contact, Corner, Feeling, Slip } from '../api'
import { braking, cause, habits, type Cause, type Habit } from '../driving'
import { BEHAVIOUR, cornerName, describePhase, num, PHASE } from '../format'
import { Figure } from './Gauges'
import { amount, inUnit, unit } from '../units'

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
const CAUSE: Record<Cause, { label: string; why: string }> = {
  setup: { label: 'La voiture', why: 'Elle glisse tour après tour, même quand tu répètes le même passage.' },
  driver: { label: 'Le pilotage', why: 'La voiture permet mieux : ton meilleur passage le montre.' },
  both: { label: 'Les deux', why: 'La voiture glisse tour après tour, et tes passages varient aussi.' },
  none: { label: 'Rien à gagner', why: 'Tes passages se valent et la voiture suit.' },
  unknown: { label: 'Trop tôt pour le dire', why: 'Il faut au moins trois tours valides.' },
}

function habitText(habit: Habit): string {
  switch (habit.type) {
    case 'brake_early':
      return `Tu freines ${num(habit.metres)} m trop tôt.`
    case 'brake_late':
      return `Tu freines ${num(habit.metres)} m trop tard, et tu le paies ensuite.`
    case 'slow_apex':
      return `Tu passes ${amount('speed', habit.speed)} trop lentement au milieu du virage.`
    case 'late_throttle':
      return `Tu remets les gaz ${num(habit.metres)} m trop loin.`
  }
}

const slipText = ({ kind, axle, laps }: Slip, lapCount: number) => {
  const wheel = axle === 'front' ? 'avant' : 'arrière'
  const what = kind === 'lock' ? `Une roue ${wheel} bloque au freinage` : `Une roue ${wheel} patine à l’accélération`
  return `${what}, ${laps} ${laps > 1 ? 'tours' : 'tour'} sur ${lapCount}.`
}

const contactText = ({ kind, axle, laps }: Contact, lapCount: number) => {
  const side = axle === 'front' ? 'avant' : 'arrière'
  const what = kind === 'floor' ? `Le châssis touche le sol à l’${side}` : `La suspension ${side} arrive en butée`
  return `${what}, ${laps} ${laps > 1 ? 'tours' : 'tour'} sur ${lapCount}.`
}

interface Props {
  corner: Corner
  /** Les contacts mesurés dans ce virage. */
  contacts: Contact[]
  /** Place du tour choisi parmi les tours valides. */
  lapIndex: number
  lapCount: number
  balanceKnown: boolean
  feeling: Feeling | undefined
  onFeeling: (value: Feeling | null) => void
}

export function CornerDetail({ corner, contacts, lapIndex, lapCount, balanceKnown, feeling, onFeeling }: Props) {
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
      {corner.slips.length + contacts.length > 0 && (
        <ul className="border-t-2 border-ink pt-2.5">
          {corner.slips.map((s) => (
            <li key={s.kind + s.axle}>{slipText(s, lapCount)}</li>
          ))}
          {contacts.map((c) => (
            <li key={c.kind + c.axle}>{contactText(c, lapCount)}</li>
          ))}
        </ul>
      )}
      <TimeLost corner={corner} />
      <BrakingPoint corner={corner} />
      {defect && (
        <div>
          <div className="line">
            <span>{BEHAVIOUR[defect.behaviour]}</span>
            <b>
              {defect.laps} {defect.laps > 1 ? 'tours' : 'tour'} sur {lapCount}
            </b>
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

function TimeLost({ corner }: { corner: Corner }) {
  const from = cause(corner)
  const { label, why } = CAUSE[from]
  // Sans temps à gagner, corriger une habitude ne servirait à rien.
  const list = from === 'driver' || from === 'both' ? habits(corner) : []
  return (
    <section className="border-t-2 border-ink pt-3">
      <div className="flex items-baseline justify-between gap-3">
        <h3 className="text-[17px] font-bold">Setup ou pilotage ?</h3>
        <b className={`tag ${from === 'setup' || from === 'both' ? 'bg-accent' : ''}`}>{label}</b>
      </div>
      <p className="mt-1.5">{why}</p>
      {list.length > 0 && (
        <>
          <p className="mt-2 font-semibold">Par rapport à ton meilleur passage :</p>
          <ul className="list-disc pl-5">
            {list.map((h) => (
              <li key={h.type}>{habitText(h)}</li>
            ))}
          </ul>
        </>
      )}
    </section>
  )
}

function BrakingPoint({ corner }: { corner: Corner }) {
  const brake = braking(corner)
  if (!brake || corner.passes.length < 2) return null
  return (
    <div>
      <div className="line">
        <span>Point de freinage</span>
        <b>{num(brake.mean)} m avant la corde</b>
      </div>
      <div className="line">
        <span>D’un tour à l’autre</span>
        <b>± {num(brake.spread)} m</b>
      </div>
    </div>
  )
}

function verdict({ defect }: Corner, feeling: Feeling | undefined): string {
  if (!feeling) return 'Facultatif. Ta réponse servira à confirmer ou à nuancer les conseils.'
  if (!defect) return 'Noté pour ce virage.'
  const same = defect.behaviour === 'understeer' ? 'front_slides' : 'rear_slides'
  return feeling === same ? 'Ton ressenti confirme la mesure.' : 'La mesure dit autre chose. C’est noté.'
}
