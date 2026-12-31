// L'extension Stream Deck de StintLab. Le logiciel d'Elgato la lance avec son
// propre Node.js. Elle relie ses touches à StintLab, sur ce PC uniquement.

import { readFileSync } from 'node:fs'
import { connect } from 'node:net'
import { join } from 'node:path'
import { createInterface } from 'node:readline'
import { drawKey } from './key.mjs'

const ID = 'fr.lucasdslvra.stintlab'
/** Port et mot de passe, écrits par StintLab à chaque lancement. */
const ADDRESS = join(process.env.LOCALAPPDATA ?? '', ID, 'streamdeck.json')
/** Attente avant de rechercher StintLab, en ms. */
const RETRY = 2000
/** Durée de chaque temps du clignotement, en ms. */
const BLINK = 500

/** `fr.lucasdslvra.stintlab.last-lap` : la question `last_lap`. */
const questionOf = (action) => action.slice(ID.length + 1).replaceAll('-', '_')
const option = (name) => process.argv[process.argv.indexOf(name) + 1]
const icons = {}
const icon = (question) =>
  (icons[question] ??= readFileSync(new URL(`icons/${question.replaceAll('_', '-')}.svg`, import.meta.url), 'utf8'))

/** Touches visibles : leur identifiant, leur question et leur dernier dessin. */
const keys = new Map()
let faces = new Map()
/** La connexion à StintLab, absente s'il est fermé. */
let app = null
let lit = false

const deck = new WebSocket(`ws://127.0.0.1:${option('-port')}`)
const tell = (event, context, payload) => deck.send(JSON.stringify({ event, context, payload }))

function draw(context) {
  const key = keys.get(context)
  const image = drawKey(key.question, icon(key.question), faces.get(key.question), app !== null, lit)
  if (image === key.image) return
  key.image = image
  tell('setImage', context, { image: `data:image/svg+xml;base64,${Buffer.from(image).toString('base64')}` })
}
const drawAll = () => [...keys.keys()].forEach(draw)
// Seules les touches qui clignotent changent de dessin.
setInterval(() => {
  lit = !lit
  drawAll()
}, BLINK)

deck.onopen = () => {
  deck.send(JSON.stringify({ event: option('-registerEvent'), uuid: option('-pluginUUID') }))
  findApp()
}
// Le logiciel Stream Deck se ferme, ou va relancer l'extension.
deck.onclose = () => process.exit()
deck.onmessage = ({ data }) => {
  const { event, action, context } = JSON.parse(data)
  if (event === 'willAppear') {
    keys.set(context, { question: questionOf(action) })
    draw(context)
  } else if (event === 'willDisappear') {
    keys.delete(context)
  } else if (event === 'keyDown') {
    if (app) app.write(`${JSON.stringify({ ask: questionOf(action) })}\n`)
    else tell('showAlert', context)
  }
}

/** Cherche StintLab, puis suit ce qu'il montre. Recommence quand il se ferme. */
function findApp() {
  const again = () => setTimeout(findApp, RETRY)
  let address
  try {
    address = JSON.parse(readFileSync(ADDRESS, 'utf8'))
  } catch {
    // StintLab n'a encore jamais été ouvert.
    again()
    return
  }
  const socket = connect(address.port, '127.0.0.1', () => socket.write(`${address.token}\n`))
  const lines = createInterface({ input: socket })
  lines.on('line', (line) => {
    faces = new Map(JSON.parse(line).faces.map((face) => [face.question, face]))
    app = socket
    drawAll()
  })
  // `close` suit toujours une erreur, que `lines` signale aussi de son côté.
  socket.on('error', () => {})
  lines.on('error', () => {})
  socket.on('close', () => {
    app = null
    drawAll()
    again()
  })
}
