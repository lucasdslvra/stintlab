import { useEffect, useState } from 'react'
import { api, type Analysis, type Corner, type Feeling, type IdealPressure, type Snapshot, type StintAnalysis } from '../api'
import { Banner, Problem } from '../components/Banner'
import { CircuitMap } from '../components/CircuitMap'
import { CornerDetail } from '../components/CornerDetail'
import { Curves } from '../components/Curves'
import { BEHAVIOUR, cornerName, headline, lapTime, num, PHASE, setupDefects } from '../format'

type View = 'map' | 'curves' | 'tyres' | 'balance'
const VIEWS: [View, string][] = [
  ['map', 'Circuit'],
  ['curves', 'Courbes'],
  ['tyres', 'Pneus'],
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

  if (state === 'loading') return <p className="hint px-8 py-6" role="status">Analyse en cours…</p>
  if (state === 'failed')
    return (
      <main className="px-8 py-6">
        <p role="alert">Analyse impossible : {problem}</p>
        {stint !== null && (
          <button className="btn mt-4" onClick={onCurrent}>
            Voir le stint en cours
          </button>
        )}
      </main>
    )
  if (!result?.analysis)
    return (
      <main className="px-8 py-6">
        <h1 className="h2">Aucun tour valide à analyser</h1>
        <p className="hint mt-1.5">
          Boucle au moins un tour propre dans l’écran Rouler, ou ouvre un ancien stint depuis l’historique.
        </p>
        {stint !== null && (
          <button className="btn mt-4" onClick={onCurrent}>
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
  const [problem, setProblem] = useState('')

  // Par défaut : le dernier tour qui n'est pas le meilleur, comparé au meilleur.
  const lap =
    laps.find((l) => l.number === lapNumber) ?? laps.findLast((l) => l !== best) ?? best
  const others = laps.filter((l) => l !== lap)
  const reference =
    others.find((l) => l.number === referenceNumber) ?? others.find((l) => l === best) ?? others[0] ?? null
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
        setProblem(String(reason))
      },
    )
  }

  const defects = setupDefects(corners)
  const loss = defects.reduce((sum, c) => sum + c.loss_ms, 0)
  return (
    <>
      <Banner
        title={analysis.balance_known ? headline(corners) : 'Équilibre impossible à mesurer.'}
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
      {problem && <Problem>Ressenti non enregistré : {problem}</Problem>}
      <main className="flex min-h-[60%] flex-wrap">
        <section className="flex min-w-0 flex-[999_1_620px] flex-col gap-5 px-8 py-6">
          <div className="flex flex-wrap items-center justify-between gap-x-5 gap-y-3">
            <div role="group" aria-label="Vue" className="flex rounded ring-2 ring-ink ring-inset">
              {VIEWS.map(([id, label]) => (
                <button
                  key={id}
                  aria-pressed={view === id}
                  onClick={() => setView(id)}
                  className="min-h-11 rounded px-4 text-[15px] font-bold aria-pressed:bg-ink aria-pressed:text-white"
                >
                  {label}
                </button>
              ))}
            </div>
            <div className="flex flex-wrap gap-5">
              <LapSelect label="Tour" laps={laps} best={best} value={lap.number} onChange={setLap} />
              {reference && (
                <LapSelect label="Comparé à" laps={others} best={best} value={reference.number} onChange={setReference} />
              )}
            </div>
          </div>
          {(view === 'map' || view === 'curves') && (
            <div role="group" aria-label="Virages" className="flex flex-wrap gap-2">
              {corners.map((c) => (
                <button
                  key={c.number}
                  className={`chip ${c.defect?.origin === 'setup' ? 'not-aria-pressed:bg-accent' : ''}`}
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
              <CircuitMap analysis={analysis} selected={corner?.number ?? 0} onSelect={select} />
              <p className="hint text-center">
                Jaune : la voiture glisse, tour après tour. Clique un virage pour voir le détail.
              </p>
              {laps.length > 1 && <WhereTimeGoes corners={worst} onSelect={select} />}
            </>
          )}
          {view === 'curves' && (
            <Curves analysis={analysis} lap={lap} reference={reference} corner={zoom ? (corner ?? null) : null} />
          )}
          {view === 'tyres' && <TyresView analysis={analysis} ideal={result.ideal_pressure} />}
          {view === 'balance' && <BalanceView analysis={analysis} />}
        </section>
        <aside className="flex min-w-0 flex-[1_1_380px] flex-col gap-5 bg-mist px-8 py-6">
          {corner ? (
            <CornerDetail
              corner={corner}
              lapIndex={laps.indexOf(lap)}
              lapCount={laps.length}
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

interface LapSelectProps {
  label: string
  laps: Analysis['laps']
  best: Analysis['laps'][number]
  value: number
  onChange: (lap: number) => void
}

function LapSelect({ label, laps, best, value, onChange }: LapSelectProps) {
  return (
    <label className="inline-flex items-center gap-2 text-[15px]">
      <span className="text-muted">{label}</span>
      <select
        value={value}
        onChange={(e) => onChange(Number(e.target.value))}
        className="min-h-11 border-b-2 border-ink bg-transparent px-1 font-semibold"
      >
        {laps.map((l) => (
          <option key={l.number} value={l.number}>
            {l.number}, {lapTime(l.time_ms)}
            {l === best ? ' (meilleur)' : ''}
          </option>
        ))}
      </select>
    </label>
  )
}

function WhereTimeGoes({ corners, onSelect }: { corners: Corner[]; onSelect: (n: number) => void }) {
  const top = corners.filter((c) => c.loss_ms >= NOTICEABLE_MS).slice(0, 4)
  const most = top[0]?.loss_ms ?? 1
  return (
    <div>
      <h2 className="h2">Où part le temps</h2>
      <p className="hint mt-0.5 mb-2.5">Écart moyen avec ton meilleur passage dans chaque virage.</p>
      {top.length === 0 && <p>Tes passages se valent partout.</p>}
      {top.map((c) => (
        <div
          key={c.number}
          className="grid grid-cols-[minmax(120px,180px)_minmax(0,1fr)_170px_64px] items-center gap-3 border-t-2 border-ink py-2.5"
        >
          <button className="text-left font-bold underline-offset-3 hover:underline" onClick={() => onSelect(c.number)}>
            {cornerName(c)}
          </button>
          <span className="h-3.5 bg-rule" aria-hidden>
            <span
              className={`block h-full ${c.defect?.origin === 'setup' ? 'bg-accent' : 'bg-ink'}`}
              style={{ width: `${(c.loss_ms / most) * 100}%` }}
            />
          </span>
          <span className="hint">
            {c.defect ? `${BEHAVIOUR[c.defect.behaviour]}, ${PHASE[c.defect.phase].toLowerCase()}` : 'Régularité'}
          </span>
          <b className="text-right tabular-nums">{num(c.loss_ms / 1000, 2)} s</b>
        </div>
      ))}
    </div>
  )
}

const WHEELS = ['Avant gauche', 'Avant droit', 'Arrière gauche', 'Arrière droit']

function TyresView({ analysis: { tyres }, ideal }: { analysis: Analysis; ideal: IdealPressure | null }) {
  return (
    <div>
      <h2 className="h2 mb-2.5">Pneus, en moyenne sur les tours valides</h2>
      <table className="table">
        <thead>
          <tr>
            {['Pneu', 'Pression à chaud', 'Intérieur', 'Milieu', 'Extérieur', 'Écart int. / ext.', 'Cœur'].map((h) => (
              <th key={h}>{h}</th>
            ))}
          </tr>
        </thead>
        <tbody>
          {tyres.map((t, i) => (
            <tr key={WHEELS[i]}>
              <td className="font-bold">{WHEELS[i]}</td>
              <td className="font-bold">{num(t.pressure, 1)} psi</td>
              <td>{num(t.inner)} °C</td>
              <td>{num(t.middle)} °C</td>
              <td>{num(t.outer)} °C</td>
              <td>{num(t.inner - t.outer)} °C</td>
              <td>{num(t.core)} °C</td>
            </tr>
          ))}
        </tbody>
      </table>
      <p className="hint mt-3">
        {ideal
          ? `Pression idéale à chaud : ${num(ideal.front, 1)} psi à l’avant, ${num(ideal.rear, 1)} à l’arrière.`
          : 'La pression idéale de cette voiture est inconnue : ses données sont dans une archive, ou aucun setup n’est choisi.'}
      </p>
    </div>
  )
}

const BALANCE = {
  slow: 'Virages lents, sous 110 km/h',
  medium: 'Virages moyens',
  fast: 'Virages rapides, plus de 160 km/h',
  entry: 'À l’entrée des virages',
  exit: 'En sortie, à la remise des gaz',
}
/** Écart qui remplit une moitié de la jauge. */
const FULL_SCALE = 0.4

function BalanceView({ analysis: { balance, balance_known } }: { analysis: Analysis }) {
  if (!balance_known)
    return <p>Le volant n’a pas pu être comparé à la trajectoire : l’équilibre de la voiture est inconnu.</p>
  return (
    <div className="flex flex-col gap-5">
      <h2 className="h2">Équilibre de la voiture</h2>
      {balance.map(({ kind, excess }) => (
        <div key={kind}>
          <div className="flex justify-between gap-3">
            <h3 className="font-bold">{BALANCE[kind]}</h3>
            <span>{verdict(excess)}</span>
          </div>
          <div className="relative mt-1.5 h-4 bg-rule" aria-hidden>
            <span className="absolute -inset-y-1 left-1/2 w-0.5 bg-ink" />
            {excess !== null && (
              <span
                className="absolute -inset-y-0.5 -ml-1.5 w-3 border-2 border-ink bg-accent"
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
  if (size < 0.07) return 'Équilibrée'
  return `${excess > 0 ? 'Sous-virage' : 'Survirage'} ${size < 0.15 ? 'léger' : 'net'}`
}
