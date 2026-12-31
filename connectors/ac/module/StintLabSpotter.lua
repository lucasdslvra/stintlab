-- Module spotter de StintLab, partie CSP
--
-- Le Python du jeu ne connait ni l'essence ni les pneus des autres voitures.
-- Custom Shaders Patch les connait : ce module les montre a StintLab. Il
-- n'ecrit aucun fichier, n'envoie rien sur internet et ne change rien au jeu.
--
-- En ligne, la physique des autres pilotes ne tourne pas sur ce PC : seul le
-- type de pneus est montre. La disposition de la page est aussi dans
-- `connectors/ac/src/supplies.rs`.

if not ac.writeMemoryMappedFile then
  return
end

local MAGIC, VERSION, MAX_CARS = 0x504D4C53, 1, 64
local CONNECTED, PHYSICS = 1, 2
local STEP = 0.2

local opened, page = pcall(ac.writeMemoryMappedFile, 'StintLabSupplies.v1', [[
  int magic;
  int version;
  int number;
  int count;
  int flags[64];
  float fuel[64];
  float wear[64];
  float km[64];
  int name[256];
]])
if not opened or not page then
  ac.log('StintLabSpotter: ' .. tostring(page))
  return
end

-- Le nom court des pneus, quatre lettres par nombre.
local function label(slot)
  local name = (ac.getTyresName(slot, -1) or ''):gsub('[^ -~]', '?'):sub(1, 16)
  for part = 0, 3 do
    local a, b, c, d = name:byte(part * 4 + 1, part * 4 + 4)
    page.name[slot * 4 + part] = (a or 0) + (b or 0) * 256 + (c or 0) * 65536 + (d or 0) * 16777216
  end
end

local function show(slot)
  local car = ac.getCar(slot)
  local flags, fuel, wear, km = 0, 0, 0, 0
  if car and car.isConnected then
    flags = CONNECTED
    if car.physicsAvailable then
      flags = CONNECTED + PHYSICS
      fuel = car.fuel
      -- Le pneu le plus use et celui qui a le plus roule : si l'un des quatre
      -- reste en place, ce n'est pas un train neuf.
      for wheel = 0, 3 do
        wear = math.max(wear, car.wheels[wheel].tyreWear)
        km = math.max(km, car.wheels[wheel].tyreVirtualKM)
      end
    end
    label(slot)
  end
  page.flags[slot] = flags
  page.fuel[slot] = fuel
  page.wear[slot] = wear
  page.km[slot] = km
end

-- Impair pendant l'ecriture : StintLab sait que la page n'est pas prete.
local number = page.number - page.number % 2
local wait, failed = 0, false

local function share()
  local count = math.min(ac.getSim().carsCount, MAX_CARS)
  for slot = 0, count - 1 do
    show(slot)
  end
  page.magic, page.version, page.count = MAGIC, VERSION, count
end

function script.update(dt)
  wait = wait - dt
  if wait > 0 or ac.getSim().isReplayActive then
    return
  end
  wait = STEP
  page.number = number + 1
  local done, problem = pcall(share)
  if done then
    number = (number + 2) % 0x40000000
    page.number = number
  elseif not failed then
    failed = true
    ac.log('StintLabSpotter: ' .. tostring(problem))
  end
end
