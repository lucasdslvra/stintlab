import { useCallback, useEffect, useMemo, useState, type FormEvent } from 'react'
import {
  api, type Advice, type Garage, type Setting, type Setup, type SetupRef, type Snapshot,
  type StintAnalysis, type Trial,
} from '../api'
import { useDriven, type Driven } from '../car3d/driven'
import { Banner, Problem } from '../components/Banner'
import { Changes } from '../components/Changes'
import { Dialog, DialogActions } from '../components/Dialog'
import { Stage } from '../components/Stage'
import { lapTime } from '../format'
import { hasTrade, helpFor } from '../help'
import { lookAt, poseOf } from '../look'
import { coldPressures, missing, unready, UNREADY, WHEELS } from '../pressures'
import {
  atLeast, attempts, controls, controlsIn, differences, effect, fixedOf, GROUPS, nextName, realValue, sameSetup, settingUnit, showPair, stepped, target,
  withUnit, type Control,
} from '../setup'
import { tuningWindow, type Spot } from '../trials'
import { amount, inUnit, tempGap, unit } from '../units'
import { ALIKE_C } from '../weather'

/** Au-delà, on ne sait plus quel changement a marché. */
const ADVISED = 2
const PRESSURE_TOLERANCE = 0.7

interface Loaded {
  garage: Garage
  active: SetupRef
  setup: Setup
  /** Dernier stint roulé avec ce setup, s'il y en a un. */
  stint: StintAnalysis | null
  /** Les réglages de la voiture pendant ce stint. */
  used: Record<string, number>
  /** Tous les stints de cette voiture ici. */
  trials: Trial[]
}

type State = { step: 'loading' } | { step: 'empty'; message: string } | ({ step: 'ready' } & Loaded)

async function load(): Promise<State> {
  const garage = await api.garage()
  const active = garage.active
  if (!active)
    return {
      step: 'empty',
      message: `Aucun setup trouvé pour la ${garage.car_name}. Dans le menu setup du jeu, enregistre celui que tu utilises, puis reviens ici.`,
    }
  const [setup, trials] = await Promise.all([api.setup(active), api.trials()])
  const last = trials.find((s) => s.setup_name === active.name)
  // Sans analyse possible, on règle quand même à la main.
  const stint = last ? await api.analyse(last.id).catch(() => null) : null
  return { step: 'ready', garage, active, setup, stint, used: last?.values ?? {}, trials }
}

interface Props {
  snapshot: Snapshot
  /** Essence demandée par la stratégie de course, en litres. */
  litres: number | null
  onDrive: () => void
  onStrategy: () => void
}

export function Tune({ snapshot, litres, onDrive, onStrategy }: Props) {
  const [state, setState] = useState<State>({ step: 'loading' })
  const driven = useDriven(snapshot)
  const [version, setVersion] = useState(0)
  // Un tour de plus peut changer les conseils, un autre setup change tout.
  const laps = snapshot.stint.valid
  useEffect(() => {
    let current = true
    load().then(
      (s) => current && setState(s),
      (reason) => current && setState({ step: 'empty', message: String(reason) }),
    )
    return () => {
      current = false
    }
  }, [laps, snapshot.setup, version])

  if (state.step === 'loading') return <p className="hint px-4 py-3.5" role="status">Lecture du setup…</p>
  if (state.step === 'empty')
    return (
      <main className="void">
        <h1>Pas encore de setup à régler</h1>
        <p>{state.message}</p>
        <button className="btn" onClick={() => setVersion(version + 1)}>
          Vérifier à nouveau
        </button>
      </main>
    )
  // Un autre setup repart sans les changements en cours.
  const road = snapshot.live?.road_temp ?? null
  return <Editor key={`${state.active.track}/${state.active.name}`} {...state} {...{ road, driven, litres, onDrive, onStrategy }} />
}

interface EditorProps extends Loaded {
  /** Température de la piste en ce moment, en °C. */
  road: number | null
  driven: Driven | null
  litres: number | null
  onDrive: () => void
  onStrategy: () => void
}

function Editor({ garage, active, setup, stint, used, trials, road, driven, litres, onDrive, onStrategy }: EditorProps) {
  const [values, setValues] = useState(() => fuelled(setup, litres))
  const [group, setGroup] = useState(litres === null ? 'tyres' : 'fuel')
  // Le réglage que montre la voiture. Sinon, le premier de la famille.
  const [shown, setShown] = useState('')
  const [asking, setAsking] = useState(false)
  const [later, setLater] = useState<string[]>([])

  const valueOf = useCallback((s: Setting) => values[s.id] ?? s.value, [values])
  const change = useCallback(
    (next: Record<string, number>) => setValues((before) => ({ ...before, ...next })),
    [],
  )
  const changes = useMemo(() => differences(setup.settings, (id) => values[id]), [setup, values])
  const all = useMemo(() => controls(setup.settings), [setup])
  const fixed = useMemo(() => fixedOf(setup), [setup])
  const groups = GROUPS.map((g) => ({
    ...g,
    controls: controlsIn(all, g.kinds),
    fixed: fixed.filter((f) => f.group === g.id),
  })).filter(
    // Le lien vers la stratégie sert même si l'essence ne se règle pas.
    (g) => g.controls.length > 0 || g.fixed.length > 0 || g.id === 'fuel',
  )
  const open = groups.find((g) => g.id === group) ?? groups[0]
  const count = changes.length
  const tests = attempts(changes)
  const current = open?.controls.find((c) => c.key === shown) ?? open?.controls[0]
  const look = lookAt(current, open?.id ?? '')
  const tyres = stint?.analysis?.tyres ?? null
  const pick = (control: Control) => {
    setShown(control.key)
    setGroup(GROUPS.find((g) => g.kinds.includes(control.kind))!.id)
  }

  return (
    <>
      <Banner
        title={!setup.limits_known ? 'Réglages à faire dans le jeu' : count === 0 ? 'Aucun réglage modifié' : count === 1 ? '1 réglage modifié' : `${count} réglages modifiés`}
        text={
          !setup.limits_known
            ? 'Sur cette voiture, tu fais les réglages dans le jeu et StintLab te dit lesquels.'
            : tests > ADVISED
            ? 'Au-delà de deux changements, difficile de savoir lequel a marché.'
            : `Base : ${active.name}. Le fichier d’origine n’est jamais modifié.`
        }
      >
        {count > 0 && (
          <button className="btn-outline" onClick={() => setValues({})}>
            Tout remettre
          </button>
        )}
        {setup.limits_known && (
          <button className="btn" disabled={count === 0} onClick={() => setAsking(true)}>
            Créer le setup et rouler
          </button>
        )}
      </Banner>
      {!setup.limits_known && (
        <p className="shrink-0 border-b border-line bg-warn-soft px-4 py-2 text-[#f3cd8d]">
          <b>Limites inconnues.</b> Les données de cette voiture manquent ou sont protégées par son auteur. Pour ne pas
          écrire une valeur impossible, StintLab ne modifie rien ici : change le réglage dans le menu setup du jeu,
          enregistre-le sous un nouveau nom, puis choisis-le dans l’écran Setups.
        </p>
      )}
      <main className="screen">
        <section className="pane">
          <div role="group" aria-label="Familles de réglages" className="flex flex-wrap gap-1">
            {groups.map((g) => {
              const touched = g.controls.filter((c) => changes.some((d) => d.key === c.key)).length
              return (
                <button
                  key={g.id}
                  className={`chip gap-1.75 ${g.controls.length === 0 && g.id !== 'fuel' ? 'not-aria-pressed:text-dim' : ''}`}
                  aria-pressed={g === open}
                  onClick={() => {
                    setGroup(g.id)
                    setShown('')
                  }}
                >
                  {g.controls.length === 0 && g.id !== 'fuel' && <Lock />}
                  {g.label}
                  {touched > 0 && <span className="rounded-lg bg-warn px-1.5 text-sm leading-4 font-semibold text-chrome">{touched}</span>}
                </button>
              )
            })}
          </div>
          <Stage
            look={look.place === 'top' ? { ...look, ...topText(stint) } : look}
            pose={poseOf(setup.settings, valueOf)}
            temps={tyres?.map((t) => [t.inner, t.middle, t.outer]) ?? null}
            driven={driven}
            carName={garage.car_name}
            chosen={shown && current?.kind === 'pressure' ? wheelOf(current.settings[0]!) : null}
            wheel={(i) => <WheelLabel wheel={i} stint={stint} settings={setup.settings} valueOf={valueOf} />}
          />
          <div className="border-t border-line">
            {open?.controls.map((c) => (
              <ControlRow
                key={c.key}
                control={c}
                valueOf={valueOf}
                onChange={(next) => {
                  change(next)
                  pick(c)
                }}
                spots={tuningWindow(trials, c)}
                shown={c === current && shown !== ''}
                onShow={() => pick(c)}
              />
            ))}
          </div>
          {open && open.fixed.length > 0 && (
            <section>
              <h2 className="h2 flex items-center gap-1.75">
                <Lock /> {open.id === 'fuel' ? 'À régler dans le jeu' : 'Non réglable sur cette voiture'}
              </h2>
              {open.fixed.map((f) => (
                <div key={f.name} className="line text-muted">
                  <span>{f.name}</span>
                  <span className="text-sm">{f.why}</span>
                </div>
              ))}
            </section>
          )}
          {open?.id === 'fuel' && (
            <div className="line">
              <span className="hint">Combien d’essence, quand s’arrêter, quand changer les pneus ?</span>
              <button className="btn-outline" onClick={onStrategy}>
                Calculer la stratégie de course
              </button>
            </div>
          )}
          <PitPressures
            {...{ stint, used, road, valueOf }}
            settings={setup.settings}
            onApply={change}
          />
        </section>
        <aside className="sheet gap-3!">
          <Advices
            {...{ stint, active, valueOf, later }}
            count={tests}
            settings={setup.settings}
            onApply={(a) => {
              change(Object.fromEntries(a.changes.map((c) => [c.id, c.to])))
              const control = all.find((c) => c.settings.some((s) => s.id === a.changes[0]?.id))
              if (control) pick(control)
            }}
            onUndo={(a) => change(Object.fromEntries(a.changes.map((c) => [c.id, c.from])))}
            onLater={(key, on) => setLater(on ? [...later, key] : later.filter((k) => k !== key))}
          />
        </aside>
      </main>
      {asking && (
        <Create
          garage={garage}
          base={active}
          values={values}
          changes={changes}
          onClose={() => setAsking(false)}
          onDone={onDrive}
        />
      )}
    </>
  )
}

/** Le changement d'essence demandé par la stratégie, s'il y en a un. */
function fuelled({ settings }: Setup, litres: number | null): Record<string, number> {
  const fuel = settings.find((s) => s.kind === 'fuel')
  const value = fuel && litres !== null ? atLeast(fuel, litres) : null
  return fuel && value !== null ? { [fuel.id]: value } : {}
}

interface RowProps {
  control: Control
  valueOf: (s: Setting) => number
  onChange: (values: Record<string, number>) => void
  /** Rythme obtenu avec les valeurs déjà essayées. */
  spots: Spot[]
  /** C'est lui que montre la voiture. */
  shown: boolean
  onShow: () => void
}

const STEP = 'min-h-7 bg-raised text-base leading-none hover:bg-hover disabled:bg-raised disabled:text-dim'

function ControlRow({ control: { name, kind, settings }, valueOf, onChange, spots, shown, onShow }: RowProps) {
  const [open, setOpen] = useState(false)
  const first = settings[0]!
  const { range } = first
  const changed = settings.some((s) => valueOf(s) !== s.value)
  const unit = settingUnit(first)
  const real = realValue(first, valueOf(first))
  const move = (steps: number) =>
    onChange(Object.fromEntries(settings.map((s) => [s.id, stepped(s, valueOf(s), steps)])))
  const blocked = (steps: number) => !range || settings.every((s) => stepped(s, valueOf(s), steps) === valueOf(s))
  const place = (value: number) =>
    range && range.max > range.min ? `${((value - range.min) / (range.max - range.min)) * 100}%` : '0%'
  const text = showPair(settings, valueOf)
  const help = helpFor(kind, first.axle)
  const fast = spots.filter((s) => s.best).map((s) => s.value)
  const [low, high] = [Math.min(...fast), Math.max(...fast)]
  const zone = [...new Set([low, high])].map((v) => showPair([first], () => v)).join(' à ')
  return (
    <div
      className={`grid grid-cols-[minmax(170px,1fr)_auto_minmax(130px,1.3fr)] items-center gap-x-6 border-b border-line px-2.5 py-1.75 ${changed ? (shown ? 'bg-accent-soft shadow-[inset_0_0_0_1px_#2d5688,inset_3px_0_0_var(--color-accent)]' : 'bg-accent-soft shadow-[inset_0_0_0_1px_#2d5688]') : shown ? 'shadow-[inset_2px_0_0_var(--color-accent)]' : ''}`}
    >
      <div>
        <div className="flex items-center gap-2 font-medium">
          <button
            className="text-left font-medium underline-offset-3 hover:underline"
            aria-pressed={shown}
            title="Voir sur la voiture"
            onClick={onShow}
          >
            {name}
          </button>
          {help && (
            <button
              className="grid size-4.5 shrink-0 place-items-center rounded-full border border-edge text-sm leading-none text-muted hover:border-accent hover:bg-accent hover:text-white aria-expanded:border-accent aria-expanded:bg-accent aria-expanded:text-white"
              aria-expanded={open}
              aria-label={`Que fait ce réglage ? ${name}`}
              title="Que fait ce réglage ?"
              onClick={() => setOpen(!open)}
            >
              ?
            </button>
          )}
        </div>
        <div className={`text-sm ${changed ? 'text-[#b2c9e6]' : 'text-muted'}`}>
          {changed ? `était à ${showPair(settings, (s) => s.value)}` : real ? `${unit}, vaut ${real}` : unit}
        </div>
      </div>
      <div className="grid grid-cols-[28px_minmax(76px,auto)_28px] items-stretch overflow-hidden rounded-[3px] border border-edge bg-well">
        <button className={STEP} aria-label={`Baisser : ${name}`} disabled={blocked(-1)} onClick={() => move(-1)}>
          −
        </button>
        <output className="px-2 text-center leading-7 font-medium tabular-nums">{text}</output>
        <button className={STEP} aria-label={`Monter : ${name}`} disabled={blocked(1)} onClick={() => move(1)}>
          +
        </button>
      </div>
      {range ? (
        <div>
          <input
            type="range"
            min={range.min}
            max={range.max}
            step={range.step}
            value={valueOf(first)}
            aria-label={name}
            aria-valuetext={text}
            onChange={(e) => {
              // Les deux roues bougent d'autant, leur écart reste le même.
              move(Math.round((Number(e.target.value) - valueOf(first)) / range.step))
            }}
            className="block h-5! w-full"
          />
          <div className="relative flex justify-between text-sm text-muted tabular-nums">
            <span>{showPair([first], () => range.min)}</span>
            {changed && (
              <span aria-hidden className="absolute -top-1.5 size-1.5 -translate-x-1/2 rounded-full bg-link" style={{ left: place(first.value) }} />
            )}
            <span>{showPair([first], () => range.max)}</span>
          </div>
          {fast.length > 0 && (
            <div className="relative mt-0.5 h-1" aria-hidden>
              <span
                className="absolute inset-y-0 min-w-2 -translate-x-1 bg-good"
                style={{ left: place(low), width: `calc(${place(high)} - ${place(low)} + 8px)` }}
              />
            </div>
          )}
        </div>
      ) : (
        <span className="hint">Limites inconnues</span>
      )}
      {fast.length > 0 && (
        <p className="col-span-3 mt-1 text-sm text-good-ink">
          Tu es le plus rapide {fast.length > 1 ? 'entre' : 'avec'} {fast.length > 1 ? zone.replace(' à ', ' et ') : zone}
          {!open && ', d’après tes essais ici'}.
        </p>
      )}
      {open && help && (
        <div className="col-span-3 my-1.5 rounded-[3px] border border-edge bg-panel px-3.5 py-3">
          <p>{help.what}</p>
          {hasTrade(help) && (
            <div className="mt-2.5 grid grid-cols-2 gap-6">
              {([help.up, help.down] as const).map(([gain, cost], i) => (
                <div key={i}>
                  <h4>{help.labels?.[i] ?? (i === 0 ? 'Si tu montes' : 'Si tu baisses')}</h4>
                  <p>Tu gagnes : {gain.charAt(0).toLowerCase() + gain.slice(1)}</p>
                  <p>Tu perds : {cost.charAt(0).toLowerCase() + cost.slice(1)}</p>
                </div>
              ))}
            </div>
          )}
          {spots.length > 0 && <Tried spots={spots} setting={first} />}
        </div>
      )}
    </div>
  )
}

function Tried({ spots, setting }: { spots: Spot[]; setting: Setting }) {
  return (
    <div className="mt-3">
      <h4>Tes essais ici</h4>
      <ul className="mt-1.5 flex flex-wrap gap-1">
        {spots.map((s) => (
          <li key={s.value} className={`tag ${s.best ? 'tag-good' : ''}`}>
            {showPair([setting], () => s.value)} : {lapTime(s.ms)}
            {s.stints > 1 && ` (${s.stints} stints)`}
          </li>
        ))}
      </ul>
      <p className="hint mt-1.5">Temps moyen de tes tours valides. Seuls les essais dans des conditions proches comptent. D’autres réglages
        ont pu changer en même temps : vérifie avec un essai A/B/A.</p>
    </div>
  )
}

const CONFIDENCE: Record<Advice['confidence'], { label: string; why: string }> = {
  high: { label: 'Sûr', why: 'Le défaut revient tour après tour et c’est le réglage le plus direct pour le corriger.' },
  medium: { label: 'Probable', why: 'Le défaut est mesuré, mais seul un essai dira si ce réglage est le bon.' },
  low: { label: 'À vérifier', why: 'La mesure ou la régularité ne suffisent pas pour en être certain. Refais un stint régulier avant de conclure.' },
}

const wheelOf = ({ axle, side }: Setting) => (side ? (axle === 'rear' ? 2 : 0) + (side === 'right' ? 1 : 0) : null)

/** Le titre de la vue du dessus : les pneus du dernier stint, ou le setup s'il n'a pas roulé. */
function topText(stint: StintAnalysis | null): { title: string; note: string } {
  if (!stint?.analysis)
    return { title: 'Pression au stand', note: 'Pas encore de pression à chaud ni de température : aucun stint avec ce setup.' }
  const ideal = stint.ideal_pressure
  const target = ideal
    ? `Cible : ${amount('pressure', ideal.front)} à l’avant, ${inUnit('pressure', ideal.rear)} à l’arrière. `
    : ''
  return { title: 'Pneus du dernier stint, à chaud', note: `${target}Trois températures par pneu, dans l’ordre du dessin.` }
}

interface WheelLabelProps {
  wheel: number
  stint: StintAnalysis | null
  settings: Setting[]
  valueOf: (s: Setting) => number
}

/** Ce qu'on lit à côté d'un pneu, vu du dessus. */
function WheelLabel({ wheel, stint, settings, valueOf }: WheelLabelProps) {
  const tyre = stint?.analysis?.tyres[wheel]
  if (!tyre) {
    const axle = wheel < 2 ? 'front' : 'rear'
    const own = settings.filter((s) => s.kind === 'pressure' && s.axle === axle)
    const cold = own.find((s) => wheelOf(s) === wheel) ?? own.find((s) => s.side === null)
    return <div className="text-lg leading-snug font-medium">{cold ? withUnit(cold, valueOf(cold)) : '–'}</div>
  }
  const ideal = stint.ideal_pressure
  const gap = ideal ? tyre.pressure - (wheel < 2 ? ideal.front : ideal.rear) : 0
  const off = Math.abs(gap) >= PRESSURE_TOLERANCE
  const temps = [tyre.inner, tyre.middle, tyre.outer].map((t) => inUnit('temp', t))
  return (
    <>
      <div>
        <span className={`text-lg leading-snug font-medium ${off ? 'text-warn' : ''}`}>{inUnit('pressure', tyre.pressure)}</span>{' '}
        {unit('pressure')}
      </div>
      {ideal && (
        <div className={`text-sm ${off ? '' : 'text-muted'}`}>
          {off ? (gap > 0 ? 'trop gonflé' : 'pas assez gonflé') : 'dans la cible'}
        </div>
      )}
      {/* Le côté extérieur est à gauche pour les roues gauches. */}
      <div className="text-sm text-soft">
        {(wheel % 2 === 0 ? temps.reverse() : temps).join(' / ')} {unit('temp')}
      </div>
    </>
  )
}

function Lock() {
  return (
    <svg width="13" height="13" viewBox="0 0 14 14" fill="none" stroke="currentColor" strokeWidth="1.4" className="shrink-0" aria-hidden>
      <path d="M3 6.5h8V12H3zM4.8 6.5v-2a2.2 2.2 0 0 1 4.4 0v2" />
    </svg>
  )
}

interface PitPressuresProps {
  stint: StintAnalysis | null
  settings: Setting[]
  /** Les réglages de la voiture pendant ce stint. */
  used: Record<string, number>
  valueOf: (s: Setting) => number
  road: number | null
  onApply: (next: Record<string, number>) => void
}

/** La pression à froid qui donne la bonne pression à chaud. */
function PitPressures({ stint, settings, used, valueOf, road, onApply }: PitPressuresProps) {
  const analysis = stint?.analysis
  if (!analysis) return null
  const ideal = stint.ideal_pressure
  const blocked = unready(analysis, ideal)
  const cold = !blocked && ideal ? coldPressures(missing(analysis, ideal), settings, used) : null
  const tested = analysis.road_temp
  return (
    <section>
      <h2 className="h2">Pression à mettre au stand</h2>
      {!cold ? (
        <p>
          {blocked
            ? UNREADY[blocked]
            : 'Les limites de pression de cette voiture ou le setup de ce stint sont inconnus : impossible de donner une valeur sûre.'}
        </p>
      ) : (
        <>
          <div className="grid grid-cols-2 gap-x-8">
            {cold.map(({ setting, from, to, short }, i) => (
              <div key={WHEELS[i]} className="line">
                <span>
                  {WHEELS[i]}
                  {short && <span className="hint block">au bout du réglage</span>}
                </span>
                <span className="tabular-nums">
                  {to === from ? 'garde ' : `${showPair([setting], () => from)}, mets `}
                  <b>{withUnit(setting, to)}</b>
                </span>
              </div>
            ))}
          </div>
          <div className="mt-2.5 flex flex-wrap items-center gap-3">
            {cold.every(({ setting, to }) => valueOf(setting) === to) ? (
              <b>Ces pressions sont en place.</b>
            ) : (
              <button className="btn-outline" onClick={() => onApply(Object.fromEntries(cold.map((c) => [c.setting.id, c.to])))}>
                Appliquer aux quatre pneus
              </button>
            )}
          </div>
          <p className="hint mt-2.5">
            Calculé pour une piste à {amount('temp', tested)}, comme pendant ce stint.
            {road !== null && Math.abs(road - tested) > ALIKE_C
              ? ` Elle est à ${amount('temp', road)} en ce moment : refais un stint avant de t’y fier.`
              : ` Si elle change de plus de ${tempGap(ALIKE_C)}, refais un stint.`}
          </p>
        </>
      )}
    </section>
  )
}

interface AdvicesProps {
  stint: StintAnalysis | null
  active: SetupRef
  settings: Setting[]
  valueOf: (s: Setting) => number
  later: string[]
  count: number
  onApply: (advice: Advice) => void
  onUndo: (advice: Advice) => void
  onLater: (key: string, on: boolean) => void
}

/** Sans les limites de la voiture, le pilote compte les crans dans le jeu. */
const inGame = ({ kind, up }: Advice['move']) =>
  kind === 'camber' ? `un cran ${up ? 'vers 0' : 'plus négatif'}` : `un cran de ${up ? 'plus' : 'moins'}`

const keyOf = ({ move }: Advice) => `${move.kind}/${move.axle}`

function Advices({ stint, active, settings, valueOf, later, count, onApply, onUndo, onLater }: AdvicesProps) {
  const analysis = stint?.analysis
  const heading = <h2>Conseils</h2>
  if (!analysis || !sameSetup(stint.setup, active))
    return (
      <>
        {heading}
        <p>
          Roule au moins trois tours valides avec « {active.name} » pour recevoir des conseils. En attendant, tu peux
          régler à la main.
        </p>
      </>
    )
  // Le setup a pu être modifié dans le jeu depuis ce stint.
  const fits = (a: Advice) => a.changes.every((c) => settings.find((s) => s.id === c.id)?.value === c.from)
  const usable = stint.advice.filter(fits)
  const fresh = usable.filter((a) => !a.tried)
  const main = fresh.filter((a) => !later.includes(keyOf(a))).slice(0, ADVISED)
  const aside = fresh.filter((a) => later.includes(keyOf(a)))
  const others = fresh.filter((a) => !main.includes(a) && !aside.includes(a)).slice(0, 3)
  const tried = usable.filter((a) => a.tried)
  const applied = (a: Advice) =>
    a.changes.length > 0 &&
    a.changes.every((c) => {
      const s = settings.find((x) => x.id === c.id)
      return s !== undefined && valueOf(s) === c.to
    })
  const describe = (a: Advice) => {
    if (a.changes.length === 0) return inGame(a.move)
    return differences(settings, (id) => a.changes.find((c) => c.id === id)?.to)
      .map((d) => `${d.from} → ${d.to}`)
      .join(', ')
  }
  return (
    <>
      <div className="heading">
        {heading}
        {settings.some((s) => s.range) && (
          <span className={`tag ${count > ADVISED ? 'tag-warn' : ''}`}>
            {count} sur {ADVISED} conseillés
          </span>
        )}
      </div>
      {main.length === 0 && (
        <p>
          {analysis.laps.length < 3
            ? 'Il faut au moins trois tours valides pour séparer la voiture du pilotage.'
            : 'Rien ne revient assez souvent pour accuser le setup. Travaille ta régularité, ou essaie à la main.'}
        </p>
      )}
      {main.map((a) => {
        const { title, why, cost } = effect(a.move)
        const on = applied(a)
        return (
          <article key={keyOf(a)} className="card">
            <div className="flex flex-wrap items-baseline justify-between gap-x-3 gap-y-1.5">
              <h3>{title}</h3>
              <b className="tag tag-solid">{describe(a)}</b>
            </div>
            <p>{why}</p>
            <p>
              <b className={`tag mr-1.5 ${a.confidence === 'high' ? 'tag-good' : ''}`}>{CONFIDENCE[a.confidence].label}</b>
              {a.reason.type === 'pressure' && a.confidence === 'high'
                ? 'La pression idéale vient des données de la voiture.'
                : CONFIDENCE[a.confidence].why}
            </p>
            <p className="hint">
              Visé : {target(a, analysis.corners)}. {cost && `Contrepartie : ${cost.charAt(0).toLowerCase()}${cost.slice(1)}`}
            </p>
            <div className="flex flex-wrap items-center gap-2">
              {on ? (
                <>
                  <span className="font-medium">Appliqué</span>
                  <button className="btn-quiet" onClick={() => onUndo(a)}>
                    Annuler
                  </button>
                </>
              ) : (
                <>
                  {a.changes.length > 0 && (
                    <button className="btn" onClick={() => onApply(a)}>
                      Appliquer
                    </button>
                  )}
                  <button className="btn-quiet" onClick={() => onLater(keyOf(a), true)}>
                    Pas maintenant
                  </button>
                </>
              )}
            </div>
          </article>
        )
      })}
      {others.length > 0 && (
        <section>
          <h3 className="h2">Autres pistes, si ça ne suffit pas</h3>
          <ul>
            {others.map((a) => (
              <li key={keyOf(a)} className="line">
                <span>
                  {effect(a.move).title}
                  <span className="hint block text-sm">
                    {describe(a)}, {CONFIDENCE[a.confidence].label.toLowerCase()}
                  </span>
                </span>
                {a.changes.length > 0 && (
                  <button className="btn-quiet" onClick={() => (applied(a) ? onUndo(a) : onApply(a))}>
                    {applied(a) ? 'Annuler' : 'Essayer'}
                  </button>
                )}
              </li>
            ))}
          </ul>
        </section>
      )}
      {aside.map((a) => (
        <p key={keyOf(a)} className="line">
          <span className="text-muted">{effect(a.move).title}, mis de côté</span>
          <button className="btn-quiet" onClick={() => onLater(keyOf(a), false)}>
            Revoir
          </button>
        </p>
      ))}
      {tried.length > 0 && (
        <p className="hint">
          Déjà essayé sans succès ici : {tried.map((a) => effect(a.move).title.toLowerCase()).join(', ')}.
        </p>
      )}
    </>
  )
}

interface CreateProps {
  garage: Garage
  base: SetupRef
  values: Record<string, number>
  changes: ReturnType<typeof differences>
  onClose: () => void
  onDone: () => void
}

function Create({ garage, base, values, changes, onClose, onDone }: CreateProps) {
  const [name, setName] = useState(() => nextName(garage))
  const [problem, setProblem] = useState('')
  const submit = async (e: FormEvent) => {
    e.preventDefault()
    try {
      await api.useSetup(await api.createSetup(base, name.trim(), Object.entries(values)))
      onDone()
    } catch (reason) {
      setProblem(String(reason))
    }
  }
  return (
    <Dialog title="Créer le setup" onClose={onClose}>
      <form onSubmit={submit} className="flex flex-col gap-3.5">
        <label className="font-medium">
          Nom
          <input className="field mt-1" value={name} onChange={(e) => setName(e.target.value)} autoFocus />
        </label>
        <div>
          <h3 className="h2">Ce qui change par rapport à « {base.name} »</h3>
          <Changes list={changes} empty="Aucun réglage modifié." />
        </div>
        <p className="hint">
          Un nouveau fichier est créé pour la {garage.car_name}, circuit {garage.track_name}. Charge-le ensuite dans le
          menu setup du jeu : StintLab ne peut pas le faire à ta place.
        </p>
        {problem && <Problem>{problem}</Problem>}
        <DialogActions>
          <button className="btn">Créer le fichier</button>
          <button type="button" className="btn-outline" onClick={onClose}>
            Annuler
          </button>
        </DialogActions>
      </form>
    </Dialog>
  )
}
