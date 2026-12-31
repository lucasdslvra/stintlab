import { useEffect, useState } from 'react'
import { api, useVoicePack, type Assistant, type Family, type Phrase, type Spotter, type Talk, type VoiceInfo, type VoicePack } from '../api'
import { num } from '../format'
import { Line } from './Line'
import { StreamDeckPlugin } from './StreamDeckPlugin'
import { WheelButtons } from './WheelButtons'

const TALKS: [Talk, string, string][] = [
  ['auto', 'Selon la séance', 'Complet en essais, normal en course, et seulement tes chronos et l’essentiel pendant un tour de qualif.'],
  ['essential', 'Essentiel', 'Seulement ce que tu ne peux pas rater : essence, fin de séance, problème.'],
  ['normal', 'Normal', 'L’essentiel, plus les chronos et la séance.'],
  ['full', 'Complet', 'Tout ce qu’il sait dire.'],
]
const RATES: [number, string][] = [[0.9, 'Lente'], [1, 'Normale'], [1.15, 'Rapide'], [1.3, 'Très rapide']]
const VOLUMES = [0.4, 0.6, 0.8, 1]
const FAMILIES: [Family, string][] = [
  ['session', 'Séance'],
  ['lap', 'Chronos et secteurs'],
  ['fuel', 'Essence'],
  ['weather', 'Conditions de piste'],
  ['tyres', 'Pneus'],
  ['race', 'Course'],
  ['spotter', 'Spotter'],
  ['flags', 'Drapeaux et incidents'],
  ['trial', 'Essai de setup'],
  ['driving', 'Pilotage'],
  ['balance', 'Comportement de la voiture'],
  ['stand', 'Bilan et conseils au stand'],
  ['cheer', 'Encouragements'],
  ['app', 'État de StintLab'],
]
const LEVELS = { essential: 'Essentiel', normal: 'Normal', full: 'Complet' }

export function AssistantSettings({ onProblem }: { onProblem: (problem: string) => void }) {
  const [assistant, setAssistant] = useState<Assistant | null>(null)
  const [voices, setVoices] = useState<VoiceInfo[] | null>(null)
  const [phrases, setPhrases] = useState<Phrase[]>([])
  useEffect(() => {
    void api.assistant().then(setAssistant)
    void api.lines().then(setPhrases)
  }, [])
  const pack = useVoicePack()
  const installed = pack?.installed
  useEffect(() => {
    void api.voices().then(setVoices)
  }, [installed])
  if (!assistant) return null

  const change = (part: Partial<Assistant>, sample?: string) =>
    api.setAssistant({ ...assistant, ...part }).then(
      (next) => {
        setAssistant(next)
        onProblem('')
        if (sample) void api.tryLine(sample)
      },
      (reason) => onProblem(String(reason)),
    )
  const { on, talk, muted, unproven, rate, volume, radio } = assistant
  const voice = voices?.find((v) => v.id === assistant.voice) ?? voices?.[0]

  return (
    <section>
      <h2 className="h2">Assistant vocal</h2>
      <Line title="Parler pendant que je roule" text="Une phrase à la fois, quand elle tient avant le prochain freinage. Coupé, il répond encore aux boutons de ton volant.">
        <button
          className="switch"
          aria-label="Parler pendant que je roule"
          aria-pressed={on}
          onClick={() => void change({ on: !on }, on ? undefined : 'X1')}
        />
      </Line>
      {voices?.length === 0 && (
        <p role="alert" className="alert my-2.5">
          Aucune voix française sur ce PC, l’assistant reste donc muet. Télécharge les voix naturelles juste en dessous.
        </p>
      )}
      <Line title="Ce qu’il dit" text={TALKS.find(([id]) => id === talk)![2]}>
        <div role="group" aria-label="Ce qu’il dit" className="segments self-center!">
          {TALKS.map(([id, name]) => (
            <button key={id} aria-pressed={talk === id} onClick={() => void change({ talk: id })}>
              {name}
            </button>
          ))}
        </div>
      </Line>
      {pack && !pack.installed && <NaturalVoices pack={pack} onProblem={onProblem} />}
      {voice && (
        <Line title="Voix" text={voice.natural ? 'Voix de synthèse, calculée sur ton PC.' : 'Installée dans Windows.'}>
          <select
            aria-label="Voix"
            className="select"
            value={voice.id}
            onChange={(e) => void change({ voice: e.target.value }, 'X1')}
          >
            {voices?.map((v) => (
              <option key={v.id} value={v.id}>
                {v.name}
              </option>
            ))}
          </select>
        </Line>
      )}
      <Line title="Effet radio" text="Comme un ingénieur qui te parle depuis les stands.">
        <button
          className="switch"
          aria-label="Effet radio"
          aria-pressed={radio}
          onClick={() => void change({ radio: !radio }, 'C1')}
        />
      </Line>
      <Line title="Vitesse" text="Plus il parle vite, plus il trouve de place entre deux virages.">
        <div role="group" aria-label="Vitesse" className="segments self-center!">
          {RATES.map(([value, name]) => (
            <button key={value} aria-pressed={Math.abs(rate - value) < 0.01} onClick={() => void change({ rate: value }, 'X1')}>
              {name}
            </button>
          ))}
        </div>
      </Line>
      <Line title="Volume" text="À régler une fois le moteur dans les oreilles.">
        <div role="group" aria-label="Volume" className="segments self-center!">
          {VOLUMES.map((value) => (
            <button key={value} aria-pressed={Math.abs(volume - value) < 0.01} onClick={() => void change({ volume: value }, 'X1')}>
              {num(value * 100)} %
            </button>
          ))}
        </div>
      </Line>
      <SpotterModule onProblem={onProblem} />
      <StreamDeckPlugin onProblem={onProblem} />
      <WheelButtons buttons={assistant.buttons} onChange={(buttons) => void change({ buttons })} />
      <h3 className="h2 mt-6">Les phrases</h3>
      <Line title="Essayer les phrases à confirmer" text="Drapeaux, pénalités, dégâts, place sur la grille et arrêt obligatoire : le jeu les annonce, mais ce n’est pas encore vérifié en piste. Il peut se tromper.">
        <button
          className="switch"
          aria-label="Essayer les phrases à confirmer"
          aria-pressed={unproven}
          onClick={() => void change({ unproven: !unproven })}
        />
      </Line>
      {FAMILIES.map(([family, name]) => {
        const list = phrases.filter((p) => p.family === family)
        const heard = !muted.includes(family)
        return (
          <div key={family} className="line items-start!">
            <details className="min-w-0 flex-1">
              <summary className="py-0.5">
                <b>{name}</b> <span className="hint">({list.length})</span>
              </summary>
              <ul className="pt-1">
                {list.map((p) => (
                  <li key={p.id} className="flex items-center gap-3 py-1">
                    <button className="chip" aria-label={`Écouter : ${p.text}`} onClick={() => void api.tryLine(p.id)}>
                      Écouter
                    </button>
                    <span className="min-w-0 flex-1 select-text">{p.text}</span>
                    {!p.proven && <span className="tag tag-warn">À confirmer</span>}
                    <span className="tag">{LEVELS[p.level]}</span>
                  </li>
                ))}
              </ul>
            </details>
            <button
              className="switch mt-1"
              aria-label={name}
              aria-pressed={heard}
              onClick={() => void change({ muted: heard ? [...muted, family] : muted.filter((f) => f !== family) })}
            />
          </div>
        )
      })}
    </section>
  )
}

const LICENSE = 'https://huggingface.co/Supertone/supertonic-3/blob/main/LICENSE'

function NaturalVoices({ pack, onProblem }: { pack: VoicePack; onProblem: (problem: string) => void }) {
  const loading = pack.percent !== null
  const download = () =>
    api.downloadVoices().then(
      () => onProblem(''),
      (reason) => onProblem(`Les voix n’ont pas pu être téléchargées. ${String(reason)}`),
    )
  return (
    <div className="line">
      <div className="min-w-0 flex-1">
        <b>Voix naturelles</b>
        <div className="hint select-text">
          Cinq voix d’homme et cinq de femme, bien plus vivantes que celles de Windows. 129 Mo à télécharger une fois,
          puis tout se passe sur ton PC. Modèle Supertonic 3, gratuit sous licence OpenRAIL-M : elle interdit notamment
          de tromper, d’imiter quelqu’un sans son accord ou de nuire. Texte complet : {LICENSE}
        </div>
      </div>
      <button className="btn" disabled={loading} onClick={() => void download()}>
        {!loading ? 'Accepter et télécharger' : pack.percent === 100 ? 'Installation…' : `${pack.percent} %`}
      </button>
    </div>
  )
}

const SPOTTER = {
  missing:
    'Il annonce les voitures à gauche, à droite, devant et derrière. Assetto Corsa ne les montre qu’à un module installé chez lui : StintLab l’ajoute dans son dossier apps, sans rien remplacer, et peut l’enlever.',
  outdated: 'Le module installé dans le jeu est incomplet ou vient d’une autre version de StintLab. Mets-le à jour.',
  foreign: 'Un dossier apps\\python\\StintLabSpotter ou apps\\lua\\StintLabSpotter qui n’est pas à StintLab existe déjà dans le jeu. StintLab n’y touche pas.',
  installed:
    'Module installé. À activer une fois dans le jeu : Options, Général, Modules d’interface (UI Modules), coche StintLabSpotter, puis relance le jeu.',
}

function SpotterModule({ onProblem }: { onProblem: (problem: string) => void }) {
  const [spotter, setSpotter] = useState<Spotter | null>(null)
  useEffect(() => {
    const read = () => void api.spotter().then(setSpotter)
    read()
    const timer = setInterval(read, 2000)
    return () => clearInterval(timer)
  }, [])
  if (!spotter) return null
  const { state, seeing } = spotter
  const set = (on: boolean) =>
    api.setSpotter(on).then(
      (next) => {
        setSpotter(next)
        onProblem('')
      },
      (reason) => onProblem(`Le spotter n’a pas pu être ${on ? 'installé' : 'enlevé'}. ${String(reason)}`),
    )
  const text = !state
    ? 'Le dossier d’Assetto Corsa est introuvable, je ne peux pas y ajouter le module.'
    : state === 'installed' && seeing
      ? 'Il voit les voitures autour de toi.'
      : SPOTTER[state]
  return (
    <Line title="Spotter" text={text}>
      <div className="flex shrink-0 gap-2 self-center">
        {(state === 'missing' || state === 'outdated') && (
          <button className="btn" onClick={() => void set(true)}>
            {state === 'missing' ? 'Ajouter au jeu' : 'Mettre à jour'}
          </button>
        )}
        {(state === 'installed' || state === 'outdated') && (
          <button className="btn" onClick={() => void set(false)}>
            Enlever du jeu
          </button>
        )}
      </div>
    </Line>
  )
}
