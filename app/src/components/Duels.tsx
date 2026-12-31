import type { ReactNode } from 'react'
import type { Race, RaceCar } from '../api'
import { coldLeft, netGap, overcut, rejoin, undercut, type Side } from '../duel'
import { num } from '../format'
import { stopNow, type RacePlan, type Strategy } from '../race'
import { NumberField } from './NumberField'

const s = (ms: number, digits = 1) => `${num(ms / 1000, digits)} s`
/** Plus près que ça de la voiture de devant, on perd l'avantage des pneus neufs. */
const TRAFFIC_MS = 2_000

/** Avant la course : l'écart que chaque manœuvre peut rattraper, tour par tour. */
export function Powers({ plan, best }: { plan: RacePlan; best: Strategy }) {
  const [stop] = best.stops
  if (!stop) return <p className="hint">Sans arrêt prévu, il n’y a ni undercut ni overcut.</p>
  if (!best.relays[1]!.tyres) return <p className="hint">Ton premier arrêt ne change pas les pneus : pas d’undercut à en attendre.</p>
  if (plan.wearMs <= 0) return <NoWear />
  const laps = [...new Set([stop.window[0], stop.after, stop.window[1]])]
  const start = plan.from?.laps ?? 0
  const rows = laps.map((lap) => {
    const side = { paceMs: null, age: (plan.from?.age ?? 0) + lap - start }
    const fresh = plan.wearMs * (side.age + 1)
    return { lap, under: fresh - plan.coldMs, over: plan.coldMs - fresh }
  })
  return (
    <>
      <table className="table">
        <thead>
          <tr>
            <th>Arrêt après le tour</th>
            <th>Undercut : gagne jusqu’à</th>
            <th>Overcut : gagne jusqu’à</th>
          </tr>
        </thead>
        <tbody>
          {rows.map(({ lap, under, over }) => (
            <tr key={lap}>
              <td>
                {lap} {lap === stop.after && <span className="tag">prévu</span>}
              </td>
              <td>{under > 0 ? s(under) : 'rien'}</td>
              <td>{over > 0 ? s(over) : 'rien'}</td>
            </tr>
          ))}
        </tbody>
      </table>
      <p className="hint">
        Pour un tour d’écart entre vos deux arrêts, avec un adversaire au même rythme et des pneus du même âge.
      </p>
    </>
  )
}

const NoWear = () => (
  <p className="hint">
    StintLab ne juge ni l’undercut ni l’overcut sans l’usure des pneus : roule un long stint, ou écris le temps perdu
    par tour.
  </p>
)

interface Props {
  race: Race
  plan: RacePlan
  best: Strategy
  /** Ce que coûte un arrêt dans la stratégie de départ. */
  usualMs: number
  /** Écarts écrits à la main, en secondes, quand le jeu ne montre pas les autres. */
  gaps: { ahead: number | null; behind: number | null }
  onGaps: (gaps: Props['gaps']) => void
}

/** Pendant la course : la voiture de devant et celle de derrière. */
export function Duels({ race, plan, best, usualMs, gaps, onGaps }: Props) {
  const mine: Side = { paceMs: race.pace_ms, age: race.age }
  const nextMs = best.stops[0]?.lostMs ?? usualMs
  // Ce que je dois encore perdre, ou ce que l'autre perdra s'il s'est moins arrêté que moi.
  const net = (c: RaceCar) => netGap(c.gap_ms!, c.stops, race.stops, c.stops < race.stops ? usualMs : nextMs)
  const near = (way: 1 | -1): RaceCar | null => {
    const typed = way > 0 ? gaps.ahead : gaps.behind
    if (!race.seeing)
      return typed === null
        ? null
        : // Rien de plus n'est connu : mêmes arrêts et même âge de pneus que moi.
          { id: way, place: 0, gap_ms: typed * 1000 * way, laps_ahead: 0, age: race.age, stops: race.stops, pace_ms: null, in_pit: false,
            age_sure: true, fuel: null, fuel_until: null, wear: null, tyres: '' }
    const side = race.cars.filter((c) => c.gap_ms !== null && c.laps_ahead === 0 && net(c) * way > 0)
    return side.sort((a, b) => Math.abs(net(a)) - Math.abs(net(b)))[0] ?? null
  }
  const [ahead, behind] = [near(1), near(-1)]
  const last = best.stops[0]?.window[1] ?? null
  return (
    <div className="flex flex-col gap-3">
      {!race.seeing && (
        <div className="flex flex-wrap gap-4">
          <NumberField label="Écart devant (s)" value={gaps.ahead} min={0} max={300} step={0.1} onChange={(v) => onGaps({ ...gaps, ahead: v })} />
          <NumberField label="Écart derrière (s)" value={gaps.behind} min={0} max={300} step={0.1} onChange={(v) => onGaps({ ...gaps, behind: v })} />
        </div>
      )}
      {best.stops.length > 0 && <Now {...{ race, plan, best }} />}
      <div className="grid grid-cols-[repeat(auto-fit,minmax(260px,1fr))] gap-3">
        {ahead && (
          <Duel title="Devant" car={ahead} gap={net(ahead)} race={race} end={best.laps}>
            {plan.wearMs > 0 ? <Attack {...{ race, plan, mine, last }} fresh={best.relays[1]?.tyres ?? false} car={ahead} gap={net(ahead)} /> : <NoWear />}
          </Duel>
        )}
        {behind && (
          <Duel title="Derrière" car={behind} gap={-net(behind)} race={race} end={best.laps}>
            {plan.wearMs > 0 ? <Defend {...{ race, plan, mine, last }} car={behind} gap={-net(behind)} /> : <NoWear />}
          </Duel>
        )}
      </div>
      {!ahead && !behind && <p className="hint">{race.seeing ? 'Personne dans le même tour que toi.' : 'Écris un écart pour savoir si un undercut passe.'}</p>}
      {(ahead || behind) && (
        <p className="hint">
          Estimé avec la même usure, le même temps et le même nombre d’arrêts pour vous deux
          {!race.seeing && ', et des pneus du même âge'}. Une marge de 0,5 s est comptée.
        </p>
      )}
    </div>
  )
}

/** `gap` : l'écart net, une fois les arrêts de chacun comptés. */
interface DuelProps {
  title: string
  car: RaceCar
  gap: number
  race: Race
  /** Dernier tour de la course. */
  end: number
  children: ReactNode
}

function Duel({ title, car, gap, race, end, children }: DuelProps) {
  const shifted = Math.abs(gap - Math.abs(car.gap_ms!)) > 1
  return (
    <div className="card">
      <div className="flex flex-wrap items-baseline justify-between gap-x-3">
        <h3>
          {title}
          {car.place > 0 && `, P${car.place}`}
        </h3>
        <b className="tabular-nums">{s(gap)}</b>
      </div>
      {car.place > 0 && (
        <p className="hint">
          {car.age === null
            ? 'Âge de ses pneus inconnu'
            : `${car.stops === 0 ? 'Pas encore arrêtée' : car.stops === 1 ? 'Un arrêt' : `${car.stops} arrêts`}, ${turns(car.age)} avec ces pneus${car.age_sure ? '' : ' s’il les a changés'}`}
        </p>
      )}
      <Aboard {...{ car, race, end }} />
      {shifted && (
        <p className="hint">
          Écart net, arrêts compris. En piste : {s(Math.abs(car.gap_ms!))} {car.gap_ms! > 0 ? 'devant' : 'derrière'} toi.
        </p>
      )}
      {children}
    </div>
  )
}

/** Ses pneus et son essence, quand Custom Shaders Patch les donne. */
function Aboard({ car, race, end }: { car: RaceCar; race: Race; end: number }) {
  const percent = (wear: number) => `${num(wear * 100)} %`
  const tyres = [
    car.tyres && `Pneus ${car.tyres}`,
    car.wear !== null && `usure ${percent(car.wear)}${race.wear === null ? '' : `, la tienne ${percent(race.wear)}`}`,
  ].filter(Boolean)
  const last = car.fuel_until
  return (
    <>
      {tyres.length > 0 && <p className="hint first-letter:uppercase">{tyres.join(', ')}</p>}
      {car.fuel !== null && (
        <p className="hint">
          Essence : {num(car.fuel)} L
          {last !== null && (last >= end ? ', assez pour finir la course' : `, arrêt au plus tard après le tour ${last}`)}
        </p>
      )}
    </>
  )
}

interface FightProps {
  race: Race
  plan: RacePlan
  mine: Side
  car: RaceCar
  /** Écart net, toujours positif. */
  gap: number
  /** Dernier tour où mon prochain arrêt convient. */
  last: number | null
}

const PITTING = 'Aux stands en ce moment : verdict à sa sortie.'
const UNKNOWN = 'Pas de verdict : l’âge des pneus de l’un de vous deux est inconnu.'
const side = (c: RaceCar): Side => ({ paceMs: c.pace_ms, age: c.age })

function Attack({ race, plan, mine, car, gap, last, fresh }: FightProps & { fresh: boolean }) {
  if (car.in_pit) return <Verdict text={PITTING} />
  if (race.stops > car.stops) return <Verdict tag="Undercut en cours" text={`Tu t’es arrêté avant lui. Pousse : il te manque encore ${s(gap)} pour passer à son arrêt.`} />
  if (last === null) return <Verdict text="Tu n’as plus d’arrêt prévu : il faut le doubler en piste." />
  if (car.stops > race.stops) {
    const stay = overcut(mine, side(car), gap, plan.wearMs, coldLeft(car.age, race.pos, plan.coldMs))
    if (!stay) return <Verdict text={UNKNOWN} />
    return stay.can ? (
      <Verdict good tag="Overcut possible" text={`Rentre à la fin ${stay.laps === 1 ? 'de ce tour' : `du tour ${race.laps + stay.laps}`} : tu peux gagner environ ${s(stay.gainMs)}.`} />
    ) : (
      <Verdict tag="Pas d’overcut" text={stay.gainMs < 0 ? `Il a des pneus plus frais : chaque tour de plus te coûte du temps, environ ${s(-stay.gainMs)} au prochain.` : `Rester en piste rapporterait ${s(stay.gainMs)}, pas assez pour passer.`} />
    )
  }
  if (!fresh) return <Verdict text="Ton prochain arrêt ne change pas les pneus : rentrer plus tôt ne suffira pas à passer." />
  const found = undercut(mine, side(car), gap, plan.wearMs, plan.coldMs)
  if (!found) return <Verdict text={UNKNOWN} />
  // Pour passer, il faut parfois qu'il attende plus que son essence ne le permet.
  if (found.can && car.fuel_until !== null && found.laps > car.fuel_until - (race.laps + 1))
    return <Verdict tag="Undercut trop court" text={`Il faudrait qu’il attende ${turns(found.laps)} après ton arrêt, mais son essence l’oblige à rentrer au plus tard après le tour ${car.fuel_until}.`} />
  if (found.can)
    return found.laps === 1 ? (
      <Verdict good tag="Undercut possible" text={`Rentre à la fin de ce tour : s’il s’arrête au tour suivant, tu passes avec environ ${s(found.aheadMs)} d’avance.`} />
    ) : (
      <Verdict good tag="Undercut possible" text={`Rentre à la fin de ce tour : tu passes s’il attend au moins ${turns(found.laps)} pour s’arrêter.`} />
    )
  const from = found.inLaps === null ? null : race.laps + 1 + found.inLaps
  return from !== null && from <= last ? (
    <Verdict tag="Pas encore" text={`Fenêtre d’undercut : arrêt après les tours ${from} à ${last}, si l’écart ne bouge pas. Il manque ${s(found.missMs)} aujourd’hui.`} />
  ) : (
    <Verdict tag="Pas d’undercut" text={`Il manque ${s(found.missMs)} et l’usure ne suffira pas avant ton arrêt. Rapproche-toi en piste.`} />
  )
}

function Defend({ race, plan, mine, car, gap, last }: FightProps) {
  if (car.in_pit) return <Verdict text={PITTING} />
  if (race.stops > car.stops) {
    const stay = overcut(side(car), mine, gap, plan.wearMs, coldLeft(race.age, race.pos, plan.coldMs))
    if (!stay) return <Verdict text={UNKNOWN} />
    return stay.can ? (
      <Verdict warn tag="Overcut à surveiller" text="Il reste en piste et peut ressortir devant toi : pousse sans attendre." />
    ) : (
      <Verdict tag="Tranquille" text="Rester en piste ne lui suffit pas pour ressortir devant toi." />
    )
  }
  if (last === null) return <Verdict text="Tu n’as plus d’arrêt prévu : garde ta place en piste." />
  // Ses pneus ne sont froids qu'au premier tour après son arrêt.
  const cold = car.stops > race.stops && (car.age ?? 0) > 0 ? 0 : plan.coldMs
  const threat = undercut(side(car), mine, gap, plan.wearMs, cold)
  if (!threat) return <Verdict text={UNKNOWN} />
  if (car.stops > race.stops)
    return threat.can ? (
      <Verdict warn tag="Undercut en cours" text="Il a des pneus neufs et peut ressortir devant toi : rentre dès que possible." />
    ) : (
      <Verdict tag="Tranquille" text="Son arrêt anticipé ne lui suffit pas encore." />
    )
  return threat.can ? (
    <Verdict
      warn
      tag="Il peut faire l’undercut"
      text={threat.laps === 1 ? 'S’il rentre avant toi, il passe. Arrête-toi le premier si ta stratégie le permet.' : `S’il rentre, tu as ${turns(threat.laps - 1)} pour t’arrêter à ton tour avant qu’il passe.`}
    />
  ) : (
    <Verdict tag="Tranquille" text={`Un undercut ne lui suffit pas : il lui manque ${s(threat.missMs)}.`} />
  )
}

const turns = (n: number) => `${n} ${n > 1 ? 'tours' : 'tour'}`

function Verdict({ tag, text, good, warn }: { tag?: string; text: string; good?: boolean; warn?: boolean }) {
  return (
    <div>
      {tag && <span className={`tag mb-1 ${good ? 'tag-good' : warn ? 'tag-warn' : ''}`}>{tag}</span>}
      <p>{text}</p>
    </div>
  )
}

/** S'arrêter à la fin de ce tour : ce que ça coûte, et où on ressort. */
function Now({ race, plan, best }: Pick<Props, 'race' | 'plan' | 'best'>) {
  const cost = plan.from ? stopNow(plan, best) : null
  if (!plan.from) return null
  const exit = race.seeing ? rejoin(race.cars, placeOf(race) - 1, best.stops[0]!.lostMs) : null
  return (
    <div className="card">
      <h3>Si tu rentres à la fin de ce tour</h3>
      <p>
        {cost === null
          ? 'Trop tôt : l’essence, les pneus ou le règlement ne le permettent pas avec ce nombre d’arrêts.'
          : cost < 100
            ? 'C’est le bon moment pour ta course.'
            : `Ta course dure ${s(cost)} de plus que prévu.`}
      </p>
      {exit && (
        <p className="hint">
          Tu ressors vers la place {exit.place}
          {exit.frontMs !== null && `, ${s(exit.frontMs)} derrière la voiture de devant`}
          {exit.behindMs !== null && `, ${s(exit.behindMs)} devant la suivante`}.
          {exit.frontMs !== null && exit.frontMs < TRAFFIC_MS && ' Attention au trafic : tu ne profiteras pas tout de suite des pneus neufs.'}
        </p>
      )}
    </div>
  )
}

/** Ma place : la seule que n'a aucune autre voiture. */
function placeOf({ cars }: Race): number {
  const taken = new Set(cars.map((c) => c.place))
  let place = 1
  while (taken.has(place)) place += 1
  return place
}
