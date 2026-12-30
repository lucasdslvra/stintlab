import { getVersion } from '@tauri-apps/api/app'
import { open, save } from '@tauri-apps/plugin-dialog'
import { useEffect, useState, type ReactNode } from 'react'
import { api, type Settings } from '../api'
import { beep } from '../beep'
import { Notice, Problem } from '../components/Banner'
import { Dialog, DialogActions } from '../components/Dialog'
import { UpdateButton } from '../components/UpdateButton'
import { num } from '../format'
import { CHOICES, setUnit, unit } from '../units'
import type { Updates } from '../update'

const TARGETS = [3, 5, 8, 10]
const WARM_UPS = [0, 1, 2, 3]
/** La télémétrie plus vieille peut être nettoyée. */
const KEEP_DAYS = 180
const BACKUP = [{ name: 'Sauvegarde StintLab', extensions: ['stintlab'] }]

const PARTS = [
  ['game', 'Dossiers du jeu'],
  ['recording', 'Enregistrement'],
  ['units', 'Unités'],
  ['storage', 'Stockage'],
  ['about', 'Mises à jour et à propos'],
] as const
type Part = (typeof PARTS)[number][0]

const size = (bytes: number) =>
  bytes < 1e9 ? `${num(Math.ceil(bytes / 1e6))} Mo` : `${num(bytes / 1e9, 1)} Go`

interface Props {
  updates: Updates
  driving: boolean
  onChangeGame: () => void
}

const UPDATE = {
  searching: 'Recherche d’une nouvelle version…',
  current: 'Tu as la dernière version.',
  failed: 'Impossible de chercher une nouvelle version. Vérifie ta connexion.',
  ready: 'Une nouvelle version est prête. StintLab se ferme, s’installe et se rouvre.',
  loading: 'Téléchargement en cours. StintLab va se fermer puis se rouvrir.',
  broken: 'La mise à jour n’a pas marché. Ta version actuelle n’a pas changé.',
}

export function Preferences({ updates, driving, onChangeGame }: Props) {
  const [settings, setSettings] = useState<Settings | null>(null)
  const [part, setPart] = useState<Part>('game')
  const [version, setVersion] = useState('')
  const [cars, setCars] = useState<[number, number] | null>(null)
  const [problem, setProblem] = useState('')
  const [notice, setNotice] = useState('')
  const [cleaning, setCleaning] = useState(false)

  useEffect(() => {
    void api.settings().then(setSettings)
    void getVersion().then(setVersion)
  }, [])
  const gameDir = settings?.game_dir
  useEffect(() => {
    void api.cars().then(setCars)
  }, [gameDir])

  const attempt = async (action: () => Promise<Settings | null>) => {
    setNotice('')
    try {
      const next = await action()
      if (next) setSettings(next)
      setProblem('')
    } catch (reason) {
      setNotice('')
      setProblem(String(reason))
    }
  }
  const backup = () =>
    attempt(async () => {
      const path = await save({ title: 'Sauvegarder l’historique', defaultPath: 'historique.stintlab', filters: BACKUP })
      if (!path) return null
      setNotice('Sauvegarde en cours…')
      await api.backup(path)
      setNotice('L’historique est sauvegardé.')
      return null
    })
  const restore = () =>
    attempt(async () => {
      const path = await open({ title: 'Reprendre une sauvegarde', filters: BACKUP })
      if (!path) return null
      setNotice('Lecture de la sauvegarde…')
      const added = await api.restore(path)
      setNotice(
        added === 0
          ? 'Toutes ces séances étaient déjà là.'
          : `${added} ${added > 1 ? 'séances ajoutées' : 'séance ajoutée'} à l’historique.`,
      )
      return api.settings()
    })
  const pick = (title: string) => open({ title, directory: true })
  if (!settings) return null

  return (
    <>
      {problem && <Problem>{problem}</Problem>}
      {notice && (
        <Notice>{notice}</Notice>
      )}
      <main className="flex flex-[1_0_auto]">
        <nav aria-label="Rubriques" className="w-52 shrink-0 border-r border-line bg-panel px-2 py-2.5">
          {PARTS.map(([id, label]) => (
            <button
              key={id}
              aria-current={part === id ? 'page' : undefined}
              onClick={() => setPart(id)}
              className="block h-8 w-full rounded-[3px] px-2.5 text-left text-soft hover:bg-raised aria-[current=page]:bg-accent-soft aria-[current=page]:text-white"
            >
              {label}
            </button>
          ))}
        </nav>
        <div className="min-w-0 max-w-4xl flex-1 px-9 py-7">
          <h1 className="mb-4 text-[19px] leading-tight">Paramètres</h1>
          {part === 'game' && (
            <section>
              <h2 className="h2">Dossiers du jeu</h2>
              <Line
                title="Assetto Corsa"
                text={settings.game_dir ?? 'Sans lui, pas de noms, de tracés ni de limites de réglage.'}
                found={settings.game_dir !== null}
              >
                <button
                  className="btn-outline"
                  onClick={() =>
                    void attempt(async () => {
                      const path = await pick('Dossier d’Assetto Corsa')
                      if (!path) return null
                      await api.setGameDir(path)
                      return api.settings()
                    })
                  }
                >
                  Changer
                </button>
              </Line>
              <Line title="Setups" text={settings.setups_dir} found={settings.setups_found}>
                <button
                  className="btn-outline"
                  onClick={() =>
                    void attempt(async () => {
                      const path = await pick('Dossier des setups')
                      return path ? api.setSetupsDir(path) : null
                    })
                  }
                >
                  Changer
                </button>
              </Line>
              {cars && (
                <Line
                  title="Voitures"
                  text={`${num(cars[0])} installées, dont ${num(cars[1])} avec des limites de réglage lisibles. Pour les autres, StintLab dit quoi changer, et tu fais le réglage dans le jeu.`}
                />
              )}
              <Line title="Jeu" text="Assetto Corsa">
                <button className="btn-outline" onClick={onChangeGame}>
                  Choisir un autre jeu
                </button>
              </Line>
            </section>
          )}
          {part === 'recording' && (
            <section>
              <h2 className="h2">Enregistrement</h2>
              <Line title="Tours valides par stint" text="Le stint se termine tout seul quand ils sont faits. Compte à partir du prochain stint.">
                <div role="group" aria-label="Tours valides par stint" className="segments self-center!">
                  {TARGETS.map((laps) => (
                    <button key={laps} aria-pressed={settings.target === laps} onClick={() => void attempt(() => api.setTarget(laps))}>
                      {laps}
                    </button>
                  ))}
                </div>
              </Line>
              <Line title="Tours de chauffe" text="Après une sortie des stands, tour de sortie compris. Ils ne comptent pas dans le stint, sauf en course où tout compte.">
                <div role="group" aria-label="Tours de chauffe" className="segments self-center!">
                  {WARM_UPS.map((laps) => (
                    <button key={laps} aria-pressed={settings.warm_up === laps} onClick={() => void attempt(() => api.setWarmUp(laps))}>
                      {laps}
                    </button>
                  ))}
                </div>
              </Line>
              <Line title="Signal sonore" text="Deux notes quand les tours valides sont faits.">
                <button
                  className="switch"
                  aria-label="Signal sonore"
                  aria-pressed={settings.sound}
                  onClick={() =>
                    void attempt(async () => {
                      const next = await api.setSound(!settings.sound)
                      if (next.sound) void beep()
                      return next
                    })
                  }
                />
              </Line>
            </section>
          )}
          {part === 'units' && <Units />}
          {part === 'storage' && (
            <section>
              <h2 className="h2">Stockage</h2>
              <Line title="Historique" text={`${size(settings.used)} utilisés sur ce PC.`}>
                <div className="flex flex-wrap gap-2">
                  <button className="btn-outline" onClick={() => void backup()}>
                    Sauvegarder
                  </button>
                  <button className="btn-outline" onClick={() => void restore()}>
                    Reprendre une sauvegarde
                  </button>
                </div>
              </Line>
              <Line title="Faire de la place" text="Efface les courbes de plus de six mois. Les chronos, les setups et les notes restent.">
                <button className="btn-outline" onClick={() => setCleaning(true)}>
                  Nettoyer
                </button>
              </Line>
            </section>
          )}
          {part === 'about' && (
            <section>
              <h2 className="h2">Mises à jour et à propos</h2>
              <Line title={`StintLab ${version}`} text="Application non officielle, sans lien avec Kunos Simulazioni." />
              <Line title="Mises à jour" text={UPDATE[updates.state.step]}>
                {updates.state.step === 'current' || updates.state.step === 'failed' ? (
                  <button className="btn-outline" onClick={() => void updates.search()}>
                    Chercher
                  </button>
                ) : (
                  <UpdateButton updates={updates} driving={driving} />
                )}
              </Line>
              <Line title="Voiture 3D générique" text="Carrosserie d’après « Car Concept » d’Eric Chadwick, © Darmstadt Graphics Group GmbH, licence CC BY 4.0 (creativecommons.org/licenses/by/4.0), modifiée. Le modèle de ta voiture est lu dans le jeu et reste sur ce PC." />
              <Line title="Confidentialité" text="Tes données restent sur ce PC. StintLab va seulement en ligne pour chercher une nouvelle version sur GitHub." />
            </section>
          )}
        </div>
      </main>
      {cleaning && (
        <Dialog title="Nettoyer la télémétrie ?" onClose={() => setCleaning(false)}>
          <p>
            Les courbes des séances de plus de six mois seront effacées pour de bon : tu ne pourras plus analyser ni
            comparer ces stints. Leurs chronos, leurs setups et leurs notes restent.
          </p>
          <DialogActions>
            <button
              className="btn btn-danger"
              onClick={() => void attempt(() => api.clean(KEEP_DAYS)).finally(() => setCleaning(false))}
            >
              Nettoyer
            </button>
            <button className="btn-outline" onClick={() => setCleaning(false)}>
              Annuler
            </button>
          </DialogActions>
        </Dialog>
      )}
    </>
  )
}

const UNITS = [
  ['pressure', 'Pression', 'Pneus à chaud. Les réglages du setup restent en psi, comme dans le jeu.'],
  ['speed', 'Vitesse', 'Voiture et vent.'],
  ['temp', 'Température', 'Pneus, air et piste.'],
] as const

function Units() {
  const [, refresh] = useState(0)
  return (
    <section>
      <h2 className="h2">Unités</h2>
      {UNITS.map(([kind, title, text]) => (
        <Line key={kind} title={title} text={text}>
          <div role="group" aria-label={title} className="segments self-center!">
            {CHOICES[kind].map((u) => (
              <button
                key={u}
                aria-pressed={unit(kind) === u}
                onClick={() => {
                  setUnit(kind, u)
                  refresh((n) => n + 1)
                }}
              >
                {u}
              </button>
            ))}
          </div>
        </Line>
      ))}
    </section>
  )
}

interface LineProps {
  title: string
  text: string
  found?: boolean
  children?: ReactNode
}

function Line({ title, text, found, children }: LineProps) {
  return (
    <div className="line">
      <div className="min-w-0 flex-1">
        <b>{title}</b>{' '}
        {found !== undefined && (
          <span className={`tag ml-1 ${found ? '' : 'tag-warn'}`}>{found ? 'Trouvé' : 'Introuvable'}</span>
        )}
        <div className="hint wrap-anywhere select-text">{text}</div>
      </div>
      {children}
    </div>
  )
}
