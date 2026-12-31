# Module spotter de StintLab
#
# Assetto Corsa ne montre aux autres programmes que la voiture du joueur. Ce
# module leur montre aussi les autres : place, vitesse, tours, stands. Il
# n'ecrit aucun fichier, n'envoie rien sur internet et ne change rien au jeu.
# StintLab l'installe et l'enleve depuis ses parametres.
#
# Ecrit pour le Python 3.3 du jeu. La disposition de la page est aussi dans
# `connectors/ac/src/spotter.rs`.
import mmap
import struct

import ac
import acsys

NAME = "StintLabSpotter"
PAGE = "StintLabSpotter.v1"
MAGIC = 0x50534C53
VERSION = 1
MAX_CARS = 64
HEADER = struct.Struct("<IIIIf")  # marque, version, numero, voitures, longueur
CAR = struct.Struct("<ii5fi")  # etat, tours, x, y, z, km/h, position, dernier tour
CONNECTED, IN_PIT = 1, 2
STEP = 1.0 / 30

page = None
length = 0.0
number = 0
wait = 0.0
failed = False


def log_once(error):
    global failed
    if not failed:
        failed = True
        ac.log(NAME + ": " + repr(error))


def acMain(version):
    global page, length
    window = ac.newApp(NAME)
    ac.setSize(window, 220, 60)
    label = ac.addLabel(window, "Le spotter de StintLab est actif.")
    ac.setPosition(label, 10, 32)
    try:
        length = float(ac.getTrackLength(0))
    except Exception as error:
        log_once(error)
    try:
        page = mmap.mmap(-1, HEADER.size + MAX_CARS * CAR.size, tagname=PAGE)
    except Exception as error:
        log_once(error)
    return NAME


def in_pitlane(car):
    # Les deux orthographes existent dans les apps du jeu.
    ask = getattr(ac, "isCarInPitlane", None) or getattr(ac, "isCarInPitline", None)
    return ask is not None and ask(car)


def read(car):
    state = acsys.CS
    x, y, z = ac.getCarState(car, state.WorldPosition)
    flags = 0
    if ac.isConnected(car):
        flags |= CONNECTED
    if in_pitlane(car) or ac.isCarInPit(car):
        flags |= IN_PIT
    return (
        flags,
        int(ac.getCarState(car, state.LapCount)),
        x,
        y,
        z,
        ac.getCarState(car, state.SpeedKMH),
        ac.getCarState(car, state.NormalizedSplinePosition),
        int(ac.getCarState(car, state.LastLap)),
    )


def acUpdate(delta):
    global number, wait
    wait -= delta
    if page is None or wait > 0:
        return
    wait = STEP
    try:
        count = min(ac.getCarsCount(), MAX_CARS)
        cars = [read(car) for car in range(count)]
        # Impair pendant l'ecriture : StintLab sait que la page n'est pas prete.
        number = (number + 1) & 0xFFFFFFFF | 1
        HEADER.pack_into(page, 0, MAGIC, VERSION, number, count, length)
        for i, car in enumerate(cars):
            CAR.pack_into(page, HEADER.size + i * CAR.size, *car)
        number = (number + 1) & 0xFFFFFFFF
        HEADER.pack_into(page, 0, MAGIC, VERSION, number, count, length)
    except Exception as error:
        log_once(error)


def acShutdown():
    if page is not None:
        page.close()
