import { useEffect, useMemo, useState } from 'react'
import type uPlot from 'uplot'
import {
  api, type Analysis, type BalanceKind, type Corner, type Feeling, type IdealPressure, type LapTrace, type Mark, type OtherLap,
  type Snapshot, type StintAnalysis,
} from '../api'
import { Banner, Problem } from '../components/Banner'
import { BrakingTable } from '../components/BrakingTable'
import { CircuitMap } from '../components/CircuitMap'
import { CornerDetail } from '../components/CornerDetail'
import { Curves, Legend } from '../components/Curves'
import { GearTable } from '../components/GearTable'
import { Ghost } from '../components/Ghost'
import { IdealLap } from '../components/IdealLap'
import { LapStrip } from '../components/LapStrip'
import { Marks } from '../components/Marks'
import { cause, type Cause } from '../driving'
import { BEHAVIOUR, cornerName, headline, LAP_STATUS, lapTime, num, setupDefects } from '../format'
import { cornerAt } from '../marks'
import { missing, unready, UNREADY, WHEELS } from '../pressures'
import { amount, inUnit, tempGap, unit } from '../units'

type View = 'map' | 'curves' | 'ghost' | 'braking' | 'gears' | 'tyres' | 'suspension' | 'balance'
const VIEWS: [View, string][] = [
  ['map', 'Circuit'],
  ['curves', 'Courbes'],
  ['ghost', 'Fantôme'],
  ['braking', 'Freinage'],
  ['gears', 'Boîte'],
  ['tyres', 'Pneus'],
  ['suspension', 'Suspension'],
  ['balance', 'Équilibre'],
]
/** En dessous, un écart entre deux passages ne veut rien dire. */
const NOTICEABLE_MS = 30

interface Props {
  /** Stint enregistré, ou `null` pour celui en cours. */
  stint: number | null
  snapshot: Snapshot
  onCurrent: () => void
  onTune: () => void
}

export function Analyse({ stint, snapshot, onCurrent, onTune }: Props) {
  const [result, setResult] = useState<StintAnalysis | null>(null)
  const [state, setState] = useState<'loading' | 'ready' | 'failed'>('loading')
  const [problem, setProblem] = useState('')
  // Le stint en cours est analysé de nouveau à chaque tour bouclé.
  const laps = stint === null ? `${snapshot.map_version}/${snapshot.stint.laps.length}` : ''

  useEffect(() => {
    let current = true
    api.analyse(stint).then(
      (r) => {
        if (!current) return
        setResult(r)
        setState('ready')
      },
      (reason) => {
        if (!current) return
        setProblem(String(reason))
        setState('failed')
      },
    )
    return () => {
      current = false
    }
  }, [stint, laps])

  if (state === 'loading') return <p className="hint px-4 py-3.5" role="status">Analyse en cours…</p>
  if (state === 'failed')
    return (
      <main className="void">
        <h1>Analyse impossible</h1>
        <p role="alert" className="select-text">
          {problem}
        </p>
        {stint !== null && (
          <button className="btn" onClick={onCurrent}>
            Voir le stint en cours
          </button>
        )}
      </main>
    )
  if (!result?.analysis)
    return (
      <main className="void">
        <h1>Aucun tour valide à analyser</h1>
        <p>
          Boucle au moins un tour propre dans l’écran Rouler, ou ouvre un ancien stint depuis l’historique.
        </p>
        {result && result.marks.length > 0 && (
          <p>
            Tu as posé {result.marks.length} {result.marks.length > 1 ? 'repères' : 'repère'} : ils s’afficheront sur le
            circuit dès qu’un tour valide aura donné le tracé.
          </p>
        )}
        {stint !== null && (
          <button className="btn" onClick={onCurrent}>
            Voir le stint en cours
          </button>
        )}
      </main>
    )
  return (
    <Report
      // Un autre stint repart de ses propres réglages d'affichage.
      key={stint ?? 'current'}
      result={result}
      analysis={result.analysis}
      onCurrent={stint === null ? undefined : onCurrent}
      onTune={onTune}
    />
  )
}

interface ReportProps {
  result: StintAnalysis
  analysis: Analysis
  onCurrent?: () => void
  onTune: () => void
}

function Report({ result, analysis, onCurrent, onTune }: ReportProps) {
  const { corners, laps } = analysis
  const all = [...laps, ...analysis.others].sort((a, b) => a.number - b.number)
  const best = laps.reduce((a, b) => (b.time_ms < a.time_ms ? b : a))
  const worst = [...corners].sort((a, b) => b.loss_ms - a.loss_ms)

  const [view, setView] = useState<View>('map')
  const [zoom, setZoom] = useState(true)
  const [cornerNumber, setCorner] = useState(
    () => (setupDefects(worst)[0] ?? worst[0])?.number ?? 0,
  )
  const [lapNumber, setLap] = useState<number | null>(null)
  const [referenceNumber, setReference] = useState<number | null>(null)
  const [feelings, setFeelings] = useState(result.feelings)
  const [deleted, setDeleted] = useState<number[]>([])
  const [problem, setProblem] = useState('')
  const marks = useMemo(() => result.marks.filter((m) => !deleted.includes(m.id)), [result, deleted])

  // Par défaut : le dernier tour qui n'est pas le meilleur, comparé au meilleur.
  const lap =
    all.find((l) => l.number === lapNumber) ?? laps.findLast((l) => l !== best) ?? best
  const others = laps.filter((l) => l !== lap)
  const reference =
    others.find((l) => l.number === referenceNumber) ?? others.find((l) => l === best) ?? others[0] ?? null
  // Un tour écarté se regarde, mais ne sert pas de référence.
  const rejected = analysis.others.find((l) => l === lap)
  const corner = corners.find((c) => c.number === cornerNumber) ?? corners[0]

  const select = (number: number) => {
    setCorner(number)
    setZoom(true)
  }
  const feel = (number: number, value: Feeling | null) => {
    const before = feelings
    setFeelings({ ...feelings, [number]: value ?? undefined })
    api.setFeeling(result.stint_id, number, value).then(
      () => setProblem(''),
      (reason) => {
        setFeelings(before)
        setProblem(`Ressenti non enregistré : ${reason}`)
      },
    )
  }
  const show = (mark: Mark) => {
    const near = cornerAt(corners, mark.pos)
    if (near) setCorner(near.number)
    // Loin après un virage, l'agrandir cacherait le repère.
    setZoom(near !== null && mark.pos >= near.phases[0]!.start && mark.pos <= near.phases.at(-1)!.end)
    if (all.some((l) => l.number === mark.lap)) setLap(mark.lap)
    setView('curves')
  }
  const deleteMark = (id: number) =>
    void api.deleteMark(result.stint_id, id).then(
      () => {
        setDeleted((ids) => [...ids, id])
        setProblem('')
      },
      (reason) => setProblem(`Repère non supprimé : ${reason}`),
    )

  const defects = setupDefects(corners)
  const list = (
    <Marks marks={marks} corners={corners} laps={all} onShow={show} onDelete={deleteMark} />
  )
  const loss = defects.reduce((sum, c) => sum + c.loss_ms, 0)
  return (
    <>
      <Banner
        title={analysis.balance_known ? headline(corners) : 'Équilibre impossible à mesurer'}
        text={summary(laps.length, defects.length, loss)}
      >
        {onCurrent ? (
          <>
            <span>
              {result.car_name}, {result.track_name}
            </span>
            <button className="btn-outline" onClick={onCurrent}>
              Voir le stint en cours
            </button>
          </>
        ) : (
          laps.length > 2 && (
            <button className="btn" onClick={onTune}>
              Voir les conseils
            </button>
          )
        )}
      </Banner>
      {problem && <Problem>{problem}</Problem>}
      <main className="screen">
        <section className="pane">
          <div className="flex flex-wrap items-center justify-between gap-x-4 gap-y-3">
            <div role="group" aria-label="Vue" className="segments">
              {VIEWS.map(([id, label]) => (
                <button
                  key={id}
                  aria-pressed={view === id}
                  onClick={() => setView(id)}
                >
                  {label}
                </button>
              ))}
            </div>
            <div className="flex flex-wrap gap-4">
              <LapSelect label="Tour" laps={all} best={best} value={lap.number} onChange={setLap} />
              {reference && (
                <LapSelect label="Comparé à" laps={others} best={best} value={reference.number} onChange={setReference} />
              )}
            </div>
          </div>
          {rejected && (view === 'map' || view === 'curves' || view === 'ghost') && (
            <p className="hint" role="status">
              Tour {rejected.number}, non valide ({why(rejected)}) : tu peux le regarder, mais il ne compte ni dans les
              conseils ni dans les moyennes.
            </p>
          )}
          {(view === 'map' || view === 'curves') && (
            <div role="group" aria-label="Virages" className="flex flex-wrap gap-1">
              {corners.map((c) => (
                <button
                  key={c.number}
                  className={`chip ${c.defect?.origin === 'setup' ? 'not-aria-pressed:border-[#6b5123] not-aria-pressed:bg-warn-soft not-aria-pressed:text-warn' : ''}`}
                  aria-label={`Virage ${c.number}, ${cornerName(c)}`}
                  aria-pressed={c === corner && (view === 'map' || zoom)}
                  onClick={() => select(c.number)}
                >
                  {c.number}
                </button>
              ))}
              {view === 'curves' && (
                <button className="chip" aria-pressed={!zoom} onClick={() => setZoom(false)}>
                  Tour complet
                </button>
              )}
            </div>
          )}
          {view === 'map' && (
            <>
              <CircuitMap analysis={analysis} selected={corner?.number ?? 0} onSelect={select} offs={lap.off} marks={marks} />
              <p className="hint">
                En orange, les virages où la voiture glisse tour après tour. Clique un virage pour voir le détail.
                {marks.length > 0 && ' En violet, les repères que tu as posés.'}
                {lap.off.length > 0 && ` En rouge, là où tu es sorti de la piste au tour ${lap.number}.`}
              </p>
              {list}
              <WholeLap {...{ analysis, lap, reference, marks }} best={best} corner={corner ?? null} />
              {laps.length > 1 && <WhereTimeGoes corners={worst} onSelect={select} />}
              {analysis.ideal && <IdealLap ideal={analysis.ideal} corners={corners} onSelect={select} />}
            </>
          )}
          {view === 'curves' && (
            <>
              <Curves {...{ analysis, lap, reference, marks }} corner={zoom ? (corner ?? null) : null} />
              {list}
            </>
          )}
          {view === 'ghost' &&
            (reference ? (
              // Deux autres tours repartent de la ligne.
              <Ghost
                key={`${lap.number}/${reference.number}`}
                {...{ analysis, lap, reference }}
                selected={corner?.number ?? 0}
                onSelect={setCorner}
              />
            ) : (
              <p>Il faut deux tours valides pour les rejouer ensemble.</p>
            ))}
          {view === 'braking' && (
            <BrakingTable corners={corners} selected={corner?.number ?? 0} onSelect={setCorner} />
          )}
          {view === 'gears' && <GearTable gearing={result.gearing} adjustable={result.gears_adjustable} />}
          {view === 'tyres' && <TyresView analysis={analysis} ideal={result.ideal_pressure} />}
          {view === 'suspension' && <SuspensionView analysis={analysis} />}
          {view === 'balance' && <BalanceView analysis={analysis} />}
        </section>
        <aside className="sheet">
          {corner ? (
            <CornerDetail
              corner={corner}
              lapIndex={laps.indexOf(lap)}
              lapCount={laps.length}
              contacts={analysis.contacts.found.filter((c) => c.corner === corner.number)}
              balanceKnown={analysis.balance_known}
              feeling={feelings[corner.number]}
              onFeeling={(value) => feel(corner.number, value)}
            />
          ) : (
            <p>Aucun virage détecté sur ce tracé.</p>
          )}
        </aside>
      </main>
    </>
  )
}

function summary(laps: number, defects: number, loss: number): string {
  if (laps < 3)
    return `${laps} ${laps > 1 ? 'tours valides' : 'tour valide'} : il en faut au moins 3 pour distinguer la voiture du pilotage.`
  if (defects === 0) return `Aucun défaut ne revient dans tes ${laps} tours valides.`
  return loss < NOTICEABLE_MS
    ? `Le même problème revient dans tes ${laps} tours valides.`
    : `Tu perds en moyenne ${num(loss / 1000, 2)} s par tour ${defects > 1 ? `dans les ${defects} virages` : 'dans le virage'} où la voiture glisse.`
}

const why = (lap: OtherLap) => LAP_STATUS[lap.status].label.split(',')[0]!.toLowerCase()

interface LapSelectProps {
  label: string
  laps: (LapTrace | OtherLap)[]
  best: Analysis['laps'][number]
  value: number
  onChange: (lap: number) => void
}

function LapSelect({ label, laps, best, value, onChange }: LapSelectProps) {
  return (
    <label className="inline-flex items-center gap-2">
      <span className="text-muted">{label}</span>
      <select
        value={value}
        onChange={(e) => onChange(Number(e.target.value))}
        className="select"
      >
        {laps.map((l) => (
          <option key={l.number} value={l.number}>
            {l.number}, {lapTime(l.time_ms)}
            {l === best ? ' (meilleur)' : ''}
            {'status' in l && ` (${why(l)})`}
          </option>
        ))}
      </select>
    </label>
  )
}

const CAUSE: Record<Cause, string> = {
  setup: 'Voiture',
  driver: 'Pilotage',
  both: 'Voiture et pilotage',
  none: 'Régulier',
  unknown: 'Trop tôt pour le dire',
}

interface WholeLapProps {
  analysis: Analysis
  lap: LapTrace
  reference: LapTrace | null
  best: LapTrace
  corner: Corner | null
  marks: Mark[]
}

function WholeLap({ analysis: { path, corners }, lap, reference, best, corner, marks: placed }: WholeLapProps) {
  const lanes = useMemo(() => {
    const places = path.map((_, i) => i / path.length)
    const speed = { label: 'Vitesse', height: 130 }
    if (!reference) return [{ ...speed, data: [places, lap.speed] as uPlot.AlignedData }]
    const gap = lap.time.map((t, i) => t - (reference.time[i] ?? t))
    return [
      { ...speed, data: [places, lap.speed, reference.speed] as uPlot.AlignedData },
      { label: 'Écart', height: 64, data: [places, gap] as uPlot.AlignedData },
    ]
  }, [path, lap, reference])
  const marks = useMemo(
    () => corners.map((c) => ({ label: String(c.number), at: c.apex, on: c === corner })),
    [corners, corner],
  )
  const bands = useMemo(
    () => (corner ? [{ from: corner.phases[0]!.start, to: corner.phases.at(-1)!.end, color: '#2f6cc433' }] : []),
    [corner],
  )
  const pins = useMemo(() => placed.map((m) => ({ at: m.pos, on: m.lap === lap.number })), [placed, lap])
  const name = (l: LapTrace) => `Tour ${l.number}, ${lapTime(l.time_ms)}${l === best ? ' (meilleur)' : ''}`
  return (
    <div>
      <div className="heading mb-2">
        <h2>Tour complet</h2>
        <span className="flex flex-wrap gap-x-5 text-sm text-muted">
          <Legend color="bg-lap" text={name(lap)} />
          {lap.off.length > 0 && <Legend color="bg-loss" text="Hors piste" />}
          {reference && <Legend color="bg-reference" text={name(reference)} />}
        </span>
      </div>
      <LapStrip lanes={lanes} corners={marks} bands={bands} offs={lap.off} pins={pins} />
    </div>
  )
}

function WhereTimeGoes({ corners, onSelect }: { corners: Corner[]; onSelect: (n: number) => void }) {
  const top = corners.filter((c) => c.loss_ms >= NOTICEABLE_MS).slice(0, 4)
  const most = top[0]?.loss_ms ?? 1
  return (
    <div>
      <h2 className="h2">Où part le temps</h2>
      <p className="hint my-2">Écart moyen avec ton meilleur passage dans chaque virage.</p>
      {top.length === 0 && <p>Tes passages se valent partout.</p>}
      {top.map((c) => (
        <div
          key={c.number}
          className="grid grid-cols-[minmax(110px,150px)_minmax(0,1fr)_200px_56px] items-center gap-3.5 border-b border-line px-2 py-1.5 hover:bg-panel"
        >
          <button className="link" onClick={() => onSelect(c.number)}>
            {cornerName(c)}
          </button>
          <span className="bar" aria-hidden>
            <span
              className={c.defect?.origin === 'setup' ? 'bg-warn' : 'bg-dim'}
              style={{ width: `${(c.loss_ms / most) * 100}%` }}
            />
          </span>
          <span className="hint">
            {CAUSE[cause(c)]}
            {c.defect && `, ${BEHAVIOUR[c.defect.behaviour].toLowerCase()}`}
          </span>
          <b className="text-right tabular-nums">{num(c.loss_ms / 1000, 2)} s</b>
        </div>
      ))}
    </div>
  )
}

function TyresView({ analysis, ideal }: { analysis: Analysis; ideal: IdealPressure | null }) {
  const { tyres } = analysis
  const blocked = unready(analysis, ideal)
  const gaps = !blocked && ideal ? missing(analysis, ideal) : null
  return (
    <div>
      <h2 className="h2">Pneus, en moyenne sur les tours valides</h2>
      <table className="table">
        <thead>
          <tr>
            {['Pneu', 'Pression à chaud', 'À changer au stand', 'Intérieur', 'Milieu', 'Extérieur', 'Écart int. / ext.', 'Cœur', 'État perdu'].map((h) => (
              <th key={h}>{h}</th>
            ))}
          </tr>
        </thead>
        <tbody>
          {tyres.map((t, i) => (
            <tr key={WHEELS[i]}>
              <td className="font-medium">{WHEELS[i]}</td>
              <td className="font-medium">{amount('pressure', t.pressure)}</td>
              <td>{gaps ? pressureGap(gaps[i]!) : '–'}</td>
              <td className="whitespace-nowrap">{amount('temp', t.inner)}</td>
              <td className="whitespace-nowrap">{amount('temp', t.middle)}</td>
              <td className="whitespace-nowrap">{amount('temp', t.outer)}</td>
              <td className="whitespace-nowrap">{tempGap(t.inner - t.outer)}</td>
              <td className="whitespace-nowrap">{amount('temp', t.core)}</td>
              <td>{t.worn === null ? '–' : num(t.worn, 2)}</td>
            </tr>
          ))}
        </tbody>
      </table>
      <p className="hint mt-2.5">
        « État perdu » : AC ne donne pas l’usure mais un état du pneu, près de 100 une fois chaud. C’est sa baisse
        depuis son meilleur moment du stint. Plus un pneu en perd, plus il s’use.
      </p>
      <p className="hint mt-2.5">
        {ideal
          ? `Pression idéale à chaud : ${amount('pressure', ideal.front)} à l’avant, ${inUnit('pressure', ideal.rear)} à l’arrière.`
          : 'La pression idéale de cette voiture est inconnue : ses données ne sont pas lisibles, ou aucun setup n’est choisi.'}
      </p>
      <p className="hint mt-2.5">
        {blocked && blocked !== 'ideal'
          ? UNREADY[blocked]
          : gaps &&
            `« À changer au stand » : dans Assetto Corsa, un psi de plus au stand en fait un de plus à chaud. Valable pour une piste vers ${amount('temp', analysis.road_temp)}, l’écran Régler donne la valeur exacte.`}
      </p>
    </div>
  )
}

const DAMPER = [
  { key: 'fast_rebound', label: 'Détente rapide', className: 'bg-dim text-white' },
  { key: 'slow_rebound', label: 'Détente lente', className: 'bg-edge text-ink' },
  { key: 'slow_bump', label: 'Compression lente', className: 'bg-[#2b5f7a] text-ink' },
  { key: 'fast_bump', label: 'Compression rapide', className: 'bg-reference text-chrome' },
] as const
/** Plus étroit, le pourcentage ne tient pas dans la barre. */
const MIN_LABEL = 0.07

function pressureGap(gap: number): string {
  const text = inUnit('pressure', gap)
  // Un écart arrondi à zéro n'a pas de signe.
  if (Number(text.replace(',', '.').replace('−', '-')) === 0) return 'rien'
  return `${gap > 0 ? '+' : ''}${text}\u00a0${unit('pressure')}`
}

const CONTACT = {
  floor: {
    title: 'Le châssis touche le sol',
    none: 'Aucun contact mesuré sur les tours valides.',
    unknown: 'Le jeu ne donne pas une hauteur de caisse crédible pour cette voiture : impossible de savoir.',
  },
  stop: {
    title: 'La suspension arrive en butée',
    none: 'Aucune suspension au bout de sa course.',
    unknown: 'La course maxi de cette voiture est inconnue ou fausse : impossible de savoir.',
  },
} as const

function Contacts({ analysis: { contacts, corners, laps } }: { analysis: Analysis }) {
  return (
    <section>
      <h2 className="h2">Voiture qui talonne</h2>
      {(['floor', 'stop'] as const).map((kind) => {
        const found = contacts.found.filter((c) => c.kind === kind)
        const known = kind === 'floor' ? contacts.floor_known : contacts.stop_known
        return (
          <div key={kind} className="border-b border-line py-2">
            <h3>{CONTACT[kind].title}</h3>
            {found.length === 0 && <p>{known ? CONTACT[kind].none : CONTACT[kind].unknown}</p>}
            <ul>
              {found.map((c) => {
                const corner = corners.find((x) => x.number === c.corner)
                return (
                  <li key={`${c.axle}${c.corner}`} className="flex justify-between gap-4 py-1">
                    <span>
                      {c.axle === 'front' ? 'Avant' : 'Arrière'}, {corner ? cornerName(corner) : 'hors virage'}
                    </span>
                    <b className="tabular-nums">
                      {c.laps} {c.laps > 1 ? 'tours' : 'tour'} sur {laps.length}, {num(c.ms / 1000, 2)} s
                    </b>
                  </li>
                )
              })}
            </ul>
          </div>
        )
      })}
      <p className="hint mt-2">
        Un contact isolé vient souvent d’un vibreur. Un conseil n’apparaît que s’il revient dans la majorité des tours.
      </p>
    </section>
  )
}

function SuspensionView({ analysis }: { analysis: Analysis }) {
  const { suspension } = analysis
  if (!suspension) return <p>Cette voiture ne donne pas le mouvement de ses suspensions.</p>
  const { wheels, lowest } = suspension
  const most = Math.max(...wheels.map((w) => w.used))
  return (
    <div className="flex flex-col gap-5">
      <section>
        <h2 className="h2">Course utilisée</h2>
        {wheels.map((w, i) => (
          <div key={WHEELS[i]} className="grid grid-cols-[130px_minmax(0,1fr)_64px] items-center gap-3 border-b border-line py-1.5">
            <span>{WHEELS[i]}</span>
            <span className="bar" aria-hidden>
              <span className="bg-soft" style={{ width: `${(w.used / most) * 100}%` }} />
            </span>
            <b className="text-right tabular-nums">{num(w.used)} mm</b>
          </div>
        ))}
        <p className="hint mt-2">Entre la position la plus détendue et la plus comprimée, sur les tours valides.</p>
      </section>
      <section>
        <h2 className="h2">Hauteur de caisse la plus basse</h2>
        <div className="line">
          <span>Avant</span>
          <b className="tabular-nums">{num(lowest[0])} mm</b>
        </div>
        <div className="line">
          <span>Arrière</span>
          <b className="tabular-nums">{num(lowest[1])} mm</b>
        </div>
      </section>
      <Contacts analysis={analysis} />
      <section>
        <h2 className="h2">Travail des amortisseurs</h2>
        {wheels.map((w, i) => (
          <div key={WHEELS[i]} className="grid grid-cols-[130px_minmax(0,1fr)] items-center gap-3 border-b border-line py-1.5">
            <span>{WHEELS[i]}</span>
            <span className="flex h-6 text-sm font-medium tabular-nums">
              {DAMPER.map(({ key, label, className }) => (
                <span
                  key={key}
                  title={`${label} : ${num(w[key] * 100)} %`}
                  className={`flex items-center justify-center overflow-hidden ${className}`}
                  style={{ width: `${w[key] * 100}%` }}
                >
                  {w[key] >= MIN_LABEL && `${num(w[key] * 100)} %`}
                </span>
              ))}
            </span>
          </div>
        ))}
        <ul className="hint mt-2 flex text-sm flex-wrap gap-x-5 gap-y-1">
          {DAMPER.map(({ key, label, className }) => (
            <li key={key} className="inline-flex items-center gap-2">
              <span aria-hidden className={`size-2.5 ${className}`} />
              {label}
            </li>
          ))}
        </ul>
        <p className="hint mt-2">
          Part du temps passée dans chaque plage, la limite entre lent et rapide étant fixée à 50 mm/s. Dans le jeu, chaque voiture a la sienne : c’est une indication. Les bosses et les
          vibreurs font travailler les réglages rapides, le freinage et les virages les réglages lents.
        </p>
      </section>
    </div>
  )
}

const balanceName = (kind: BalanceKind) => ({
  slow: `Virages lents, sous ${amount('speed', 110)}`,
  medium: 'Virages moyens',
  fast: `Virages rapides, plus de ${amount('speed', 160)}`,
  entry: 'À l’entrée des virages',
  exit: 'En sortie, à la remise des gaz',
})[kind]
/** Écart qui remplit une moitié de la jauge. */
const FULL_SCALE = 0.4
/** En dessous, la voiture est équilibrée. */
const EVEN = 0.07

function BalanceView({ analysis: { balance, balance_known } }: { analysis: Analysis }) {
  if (!balance_known)
    return <p>Le volant n’a pas pu être comparé à la trajectoire : l’équilibre de la voiture est inconnu.</p>
  return (
    <div className="flex flex-col gap-3.5">
      <h2 className="h2">Équilibre de la voiture</h2>
      {balance.map(({ kind, excess }) => (
        <div key={kind}>
          <div className="flex justify-between gap-3">
            <h3>{balanceName(kind)}</h3>
            <span>{verdict(excess)}</span>
          </div>
          <div className="relative mt-1.5 h-4" aria-hidden>
            <span className="absolute inset-x-0 top-1.75 h-0.5 bg-edge" />
            <span className="absolute inset-y-0 left-1/2 w-px bg-muted" />
            {excess !== null && (
              <span
                className={`absolute inset-y-0 -ml-0.75 w-1.5 rounded-[1px] ${Math.abs(excess) < EVEN ? 'bg-lap' : 'bg-warn'}`}
                style={{ left: `${50 - Math.max(-1, Math.min(1, excess / FULL_SCALE)) * 48}%` }}
              />
            )}
          </div>
        </div>
      ))}
      <div className="hint flex justify-between">
        <span>Sous-virage, l’avant glisse</span>
        <span>Neutre</span>
        <span>Survirage, l’arrière glisse</span>
      </div>
    </div>
  )
}

function verdict(excess: number | null): string {
  if (excess === null) return 'Pas de mesure'
  const size = Math.abs(excess)
  if (size < EVEN) return 'Équilibrée'
  return `${excess > 0 ? 'Sous-virage' : 'Survirage'} ${size < 0.15 ? 'léger' : 'net'}`
}
