import { useEffect, useState } from 'react'
import { api, type Assistant, type Family, type Phrase, type Talk } from '../api'
import { num } from '../format'
import { Line } from './Line'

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
  ['trial', 'Essai de setup'],
  ['cheer', 'Encouragements'],
  ['app', 'État de StintLab'],
]
const LEVELS = { essential: 'Essentiel', normal: 'Normal', full: 'Complet' }

export function AssistantSettings({ onProblem }: { onProblem: (problem: string) => void }) {
  const [assistant, setAssistant] = useState<Assistant | null>(null)
  const [voices, setVoices] = useState<{ id: string; name: string }[] | null>(null)
  const [phrases, setPhrases] = useState<Phrase[]>([])
  useEffect(() => {
    void api.assistant().then(setAssistant)
    void api.voices().then(setVoices)
    void api.lines().then(setPhrases)
  }, [])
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
  const { on, talk, muted, rate, volume } = assistant
  const voice = voices?.find((v) => v.id === assistant.voice) ?? voices?.[0]

  return (
    <section>
      <h2 className="h2 mb-2.5">Assistant vocal</h2>
      <Line title="Parler pendant que je roule" text="Une phrase à la fois, quand elle tient avant le prochain freinage.">
        <button className="chip" aria-pressed={on} onClick={() => void change({ on: !on }, on ? undefined : 'X1')}>
          {on ? 'Activé' : 'Coupé'}
        </button>
      </Line>
      {voices?.length === 0 && (
        <p role="alert" className="mb-3 border-2 border-ink bg-accent p-3">
          Aucune voix française dans Windows, l’assistant reste donc muet. Ajoute-la dans Paramètres, Heure et langue,
          Langue et région : ouvre les options du français et installe la synthèse vocale. Puis relance StintLab.
        </p>
      )}
      <Line title="Ce qu’il dit" text={TALKS.find(([id]) => id === talk)![2]}>
        <div role="group" aria-label="Ce qu’il dit" className="flex flex-wrap gap-2">
          {TALKS.map(([id, name]) => (
            <button key={id} className="chip" aria-pressed={talk === id} onClick={() => void change({ talk: id })}>
              {name}
            </button>
          ))}
        </div>
      </Line>
      {voice && (
        <Line title="Voix" text="Les voix françaises installées dans Windows.">
          <select
            aria-label="Voix"
            className="min-h-11 rounded border-2 border-ink bg-white px-3 font-semibold"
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
      <Line title="Vitesse" text="Plus il parle vite, plus il trouve de place entre deux virages.">
        <div role="group" aria-label="Vitesse" className="flex gap-2">
          {RATES.map(([value, name]) => (
            <button key={value} className="chip" aria-pressed={Math.abs(rate - value) < 0.01} onClick={() => void change({ rate: value }, 'X1')}>
              {name}
            </button>
          ))}
        </div>
      </Line>
      <Line title="Volume" text="À régler une fois le moteur dans les oreilles.">
        <div role="group" aria-label="Volume" className="flex gap-2">
          {VOLUMES.map((value) => (
            <button key={value} className="chip" aria-pressed={Math.abs(volume - value) < 0.01} onClick={() => void change({ volume: value }, 'X1')}>
              {num(value * 100)} %
            </button>
          ))}
        </div>
      </Line>
      <h3 className="mt-5 mb-2 text-lg font-bold">Les phrases</h3>
      {FAMILIES.map(([family, name]) => {
        const list = phrases.filter((p) => p.family === family)
        const heard = !muted.includes(family)
        return (
          <div key={family} className="line items-start">
            <details className="min-w-0 flex-1">
              <summary className="cursor-pointer py-2">
                <b>{name}</b> <span className="hint">({list.length})</span>
              </summary>
              <ul className="pt-1">
                {list.map((p) => (
                  <li key={p.id} className="flex items-center gap-3 py-1">
                    <button className="chip" aria-label={`Écouter : ${p.text}`} onClick={() => void api.tryLine(p.id)}>
                      Écouter
                    </button>
                    <span className="min-w-0 flex-1 select-text">{p.text}</span>
                    <span className="tag">{LEVELS[p.level]}</span>
                  </li>
                ))}
              </ul>
            </details>
            <button
              className="chip"
              aria-label={name}
              aria-pressed={heard}
              onClick={() => void change({ muted: heard ? [...muted, family] : muted.filter((f) => f !== family) })}
            >
              {heard ? 'Activé' : 'Coupé'}
            </button>
          </div>
        )
      })}
    </section>
  )
}
