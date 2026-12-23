PandaMart v8
Windows, offline story mode only
For stock VODKA with game build 1794606036 and VISE 0.9.8 or newer

New players

Use your own game and VODKA. Keep the old ready-to-run PandaMart
edition separate. That edition already includes the mod. On NVIDIA
systems, stock VODKA checks its driver profile at startup and writes
the shader heap setting if needed.

PandaMart needs VISE 0.9.8 or newer. VISE is a separate download
from its own page. It is not part of this ZIP.

1. Close the game and back up your saves.
2. Install VISE 0.9.8 or newer as its own page describes. Start the
   game once and check that VISE runs. VODKA's Native mods switch is
   not needed for VISE or for PandaMart.
3. Extract PandaMart-v8.zip.
4. Copy its plugins folder into the folder that contains
   vise_core.dll. Merge the folders if prompted.
5. Start story mode and open the phone.
6. Highlight PandaMart and press A.

Check these paths in the folder that contains vise_core.dll.

    plugins\phonemod.asi
    plugins\pandamart.ini
    plugins\catalog\

VISE loads PandaMart. Do not enable a PandaMart file in VODKA's
Mods tab. Choose Edit furniture at a supported home to open the
Pandakea catalog.

Updating from v7 or older

Older versions were a file such as phonemod-v7.dll in the mods
folder beside vodka.exe. This version does not start from there.

1. Close the game. Back up your game saves, mods\phonemod-saves and
   mods\pandamart.ini. Leave the matching saves in place.
2. Install VISE 0.9.8 or newer if you do not have it.
3. Move every older PandaMart file such as phonemod*.dll and
   phonemod.asi out of your mods folders, or disable it in VODKA's
   Mods tab. Leave other mods alone.
4. Extract PandaMart-v8.zip and copy its plugins folder into the
   folder that contains vise_core.dll.
5. To keep your settings, copy your mods\pandamart.ini over
   plugins\pandamart.ini. If you have a mods\phonemod.ini, copy it
   into plugins as well. Missing prices use the new defaults.

Do not move phonemod-saves. PandaMart finds mods\phonemod-saves by
itself and keeps using it. Homes, money and businesses are in your
saves and do not change.

PandaMart reads its settings and its pictures from the folder of
phonemod.asi. The older mods\pandamart.ini and mods\catalog are no
longer read. You can delete them after step 5 once the game runs.

Keep one copy of PandaMart only. If a second copy of this version
is loaded, the one that VISE loaded runs, the other stays off, and
phonemod.log names both. A v7 file that is still enabled runs
beside the new one. Two copies can hide map markers and interfere
with the phone.

The ZIP includes 272 external photos: the 266 of v7 and six new
ones of The Motor Gallery, Starfish Island Mansion and Lake
Tallaloko Bungalow. Some pets have no portrait. The plugin file
contains all 662 Pandakea furniture photos.

Changes in v8

PandaMart is now a VISE plugin. It names the game's functions the
way VISE does and places its hooks through VISE. Your saves,
settings and prices carry over.

Private office. Open Services, then Private office, then Mina Park.
Mina is your personal assistant. Her page links to your guest list,
your events and private sales.

Guest list and events. Choose one guest, then Host an event: a
House party inside a home you own, a Car show at The Motor Gallery,
an Island reception at the island mansion or a Yacht party aboard a
yacht you requested from My Vehicles. Walk up to your guest. Within
five meters, once they have settled, the meeting counts. Send
everyone home ends the event. Otherwise it ends at 6 AM on the game
clock.

    Standing     Points   Guest
    New client   0        Ines Vale
    Regular      2        Leon Pike
    Preferred    4        Vera Cho
    Principal    7        Dane West

A meeting is one point, and the first meeting with a guest one more.
Each car won at the auction is one point. Your wealth, properties,
businesses and vehicles add up to four points.

Private sales. Each meeting with Leon takes 5% off storefronts you
do not own yet, up to 15%. After you meet Vera, the private car
auction opens. Beat Dane's offer by 6 AM. A winning bid buys the car
at once, so check your garage space. Losing bids cost nothing. You
can win one car per auction day. The next car arrives at 6 AM.

Car at my door. Set a destination on the map. Inside a home you own,
choose Car at my door in Mina's office. Leave home within three
minutes. Cancel from Chauffeur under Private transport.

The Motor Gallery. $2,500,000 by default. Take the lift at Sunrise
Premium Autos. Three floors with six turntables each show cars from
your garages. Hold Y at a side lift to change floors. The center
lift returns you to the street. The gallery is display only. To
drive a car, request it from its garage.

Two new homes. Starfish Island Mansion, $3,250,000 by default. Lake
Tallaloko Bungalow, $325,000 by default. Hold Y at the door to
enter. House staff can be hired for both.

Your own home. Draw a home, preview it on a building plot and buy it.
Open Services, then Design office, for directions to the Vice Seven
lobby. Drawing is free.

1. At the scale model in the lobby, hold Y to open the design table.
   On keyboard, use the Enter Vehicle key (F by default).
2. Draw your floors and rooms. A floor holds up to 16 rooms. Choose the
   style, the light, the windows, the floors and the furniture.
3. Save the drawing. The map then shows both building plots. Go to one
   on foot and hold Y to preview your home.
4. Walk through it. Then open PandaMart on your phone and buy it there.

A home has up to 5 floors. Room types are living room, dining
room, kitchen, bedroom, bathroom, dressing room, study, library,
theater, gym, bar, vault and aquarium. The styles are Warm modern, Light
marble, Dark club and Classic. Each room can have its own style.

    Building plot   Price        How to get there
    Watson Bay      $850,000     By road
    West Key        $1,700,000   By boat or helicopter

You pay for the plot and for each square metre of all floors and the
garage, $2,500 by default. The second floor adds $250,000 by default,
and each further floor costs 50% more than the one below it. On the
square metre, a home all in Light marble costs 10% more, a room with
little furniture 10% and a room with all its furniture 20%. The page on
your phone shows the full price and what does not fit.

You can own one home on a plot. To change it, draw again at the design
office, preview the changes at your plot and pay the difference. If the
new home is cheaper, you pay nothing and get no money back.

PandaMart builds each floor of your home in one piece. The walls, the
stairs, the bookcases, the kitchen counters and the wardrobes are part
of it. It writes the floors to phonemod-saves\models. You do not have to
back up this folder. With drawn_home_whole_floors = 0 in pandamart.ini
it builds homes of single parts, and then a large home stops at two or
three floors.

If the game closes while your home loads, the next start builds it
again. After two such starts in a row, the plot asks you first. Hold Y
there to build the home. Your home and your money stay in your save.

Known limits. A bed in your own home does not save the game yet, so save
elsewhere. After loading, the game can place you away from your home.
All floors of a home have the same outline. A house has at most 24
lamps, so a large one can have rooms and halls without a lamp. On the
table in the lobby, the model of a large house can show only its lower
floors, and some furniture is not on the model. The home on your plot
has all of it.

Fixes. A Jubilee that was delivered without its parts is repaired
from its factory preset. The Submersible is shown as Unavailable
and is refused before any charge. It is unavailable in this game
build.

Included from v7

On equipped decks of the cruise ship, the game handles walking,
sprinting and turning. The floor travels with you. The lift waits
for your footing to settle before moving. If the moving floors are
unavailable, the previous walking controls stay on. Reaching a wall
or the edge of a mapped walkway can also switch you back for the
rest of that boarding.

Included from v6.8

The hull, decks and crew move together more smoothly when the game
skips an update. If the ship stalls while you are far from the helm,
the captain can resume the trip after checking for clear water.

Included from v6.7

Your itinerary is your business. PandaMart removes all six known
tracker types from vehicles you buy. That includes boats and
aircraft from your hangar.

You can collect cash from the Panda Key vault with an empty BuckMe
account. If a receipt goes missing, PandaMart checks the deposit
before settling the payout. Couriers now turn around before walking
out of the vault.

Phone and furniture

Use the D-pad to move, A to choose and B to go back. Switch PandaMart
tabs with LB and RB. Press B or Backspace to dismiss a floating hint.
In the full list, choose Close at the top with A or Enter.

Visit a home you own. Open Pandakea, choose a department and an item,
then select Preview in room. Or select Edit furniture on the home's
PandaMart page and use Y or F to open the catalog.

    Move                 Left stick or WASD
    Look                 Right stick or mouse
    Rotate               LB and RB or Tab and Q
    Turn 15 degrees      D-pad left/right or left/right arrows
    Adjust height        D-pad up/down or up/down arrows when offered
    Buy and place        A or Enter
    Cancel preview       B or Backspace

You pay when you confirm placement. Use My furniture to move or store
supported items and upgrades. Retrieve a stored item for free. A reset
returns purchased furniture to storage. Save your game to keep changes.
Only selected original furnishings can be hidden and restored.

Services

Open the Services tab for Private office, Private transport, Medical
cover and Arms dealer. Choose Private transport to request a driver
or helicopter.

PandaMed Platinum

1. Under Homes, select a property you own.
2. Choose Make it your main home.
3. Under Services, open Medical cover.
4. Select PandaMed Platinum. The default price is $500,000 once.

New damage while on foot at 35% health or less can dispatch six
armed medics. They attempt to take you home by helicopter or armored
truck. If a prompt asks you to meet the truck outside, leave the
building. You have 45 seconds from ground dispatch to board.
If the truck drops you at your front door, stay there for a few
seconds to go inside. Walk away to stay outdoors.

Blocked routes or an active ride can prevent extraction. Dispatch
resets after 90 seconds. Your wanted level can stay active at home.

Arms dealer

1. On foot, stand near a road.
2. Under Services, open Arms dealer and choose Call dealer.
3. If the truck parks, walk up to the driver's window.
4. Follow the prompt to browse. Press A to review an order or B to
   go back.

The truck can fail to reach the curb. If it cannot stop, try another
street. Check your inventory and balance before repeating an order.

Prices and language

Close the game before editing settings. Copy entries from the
pandamart.ini in the v8 ZIP into the matching sections of your file.
Furniture prices are under [furniture] and dealer prices under
[dealer]. Each dealer price covers one order. Use 0 for a free order
or default to restore its price.

The new prices are these entries.

    [homes]
    starfish_island_mansion = 3250000
    lake_tallaloko_bungalow = 325000

    [garages]
    motor_gallery = 2500000

To change the one-time medical price, edit this entry.

    [insurance]
    pandamed_platinum = 500000

The phone follows the game or system language. To pick a language,
add a line such as LARP_PANDAMART_LANG=es-MX to plugins\phonemod.ini
and restart. Use auto to follow the game again. See I18N.md in
source.zip for all 13 language tags. Some text remains in English.

Saves and BuckMe

Keep phonemod-saves with its matching game save. Back up both state
and lot files, especially for BuckMe balances over $400,000. The mod
supports up to $1,000,000,000 in BuckMe. Before unlocking BuckMe,
only spendable wallet cash counts. If a payment is uncertain, check
your balance and purchase status before trying again.

A new install keeps phonemod-saves in the plugins folder beside
phonemod.asi. An install updated from v7 keeps using the
phonemod-saves it had, in the mods folder.

If migrating from the built-in edition, also back up 7952987A\larp-mod
in VODKA's data folder. A slot without a DLL record can import matching
built-in files. The next game save writes to phonemod-saves. Keep the
two installations separate after that.

Cruise ship beta

Back up your save before buying. No refunds. Some interiors, textures
and routes are unfinished. Expect gaps, dark rooms and uneven movement
on some turns. Sailing can briefly pause near the pool.
Choose Go ashore for the Dalton Island jetties.

To keep the previous walking controls, add this line to
plugins\phonemod.ini beside phonemod.asi and restart the game.
PHONEMOD_CRUISE_NATIVE_WALK=0

Troubleshooting

PandaMart shows one of these three messages in a small window when
it cannot start. The game runs on without PandaMart. The window
appears about three minutes after the game does, or at once if VISE
does not fit. phonemod.log has the same text after "phonemod: off:"
with the reason.

- "PandaMart is off. It needs VISE 0.9.8 or newer. Install it and
  start the game again."
  No VISE is running in the game, or the VISE that runs is older
  than 0.9.8. Install or update VISE. If you think VISE is
  installed, check that the game loads it: vise.log is written anew
  at every start.
- "PandaMart is off. Its file is in the wrong folder. Move it to
  VISE's plugins folder and start the game again."
  VISE is running, but the PandaMart file is somewhere else, usually
  in the mods folder of an older install. phonemod.log names the
  file and the folder it belongs in. Move the file there. Its name
  must end in .asi.
- "PandaMart is off. The installed VISE does not fit this PandaMart.
  Update both. Your homes, money and businesses stay in your save."
  VISE is running and PandaMart cannot work with it. The reason is
  in phonemod.log. Update VISE and PandaMart to their newest
  versions. If the file is already in VISE's plugins folder and VISE
  did not load it, vise.log in VISE's folder says why.

- If none of these appears and PandaMart is not on the phone, look
  for "phonemod: on after" in phonemod.log. If the line is there,
  PandaMart started. Then check that only one PandaMart file is
  loaded and which grid page VISE assigns to the app. Remove any old
  LARP_SHOP_PHONE_GRIDAPP=0 setting from phonemod.ini.
- phonemod.log is in the folder that holds phonemod-saves. For a new
  install that is the plugins folder, beside phonemod.asi. For an
  install updated from v7 it is the mods folder. The mod uses
  LARP_DATA_DIR instead if it is set. PHONEMOD_LOG can change the
  log path. The log starts anew at every start of the game, so copy
  it before restarting. Include vise.log from the same launch.
  Remove personal details before sharing.
- Standalone ViceHook is optional. PandaMart v6.5 used ACDevkit
  ViceHook 0.3.5 in testing.
  If a startup warning names ViceHook, save the log, close the game
  and disable the standalone copy shown in the warning. Keep VISE's
  own bridge in place. A successful session with the standalone host
  logs "ViceHook: first PandaMart update completed" in phonemod.log.
- If businesses stay unavailable, look for "business: off" in
  phonemod.log. Restart with only PandaMart enabled to check for a
  conflict. Keep your save.

Source, licences and checksums

Players only need the plugins folder. The full ZIP also includes
source.zip, NOTICE.txt, licence files and SHA256SUMS.txt. Browse the
source at https://github.com/Leering/PandaMart/tree/v8
Check downloads against the SHA-256 digests on the release page.
https://github.com/Leering/PandaMart/releases/tag/v8

To rebuild the Windows DLL with all furniture photos, install Rust via
rustup, Visual Studio Build Tools with the x64 C++ workload and the
Windows SDK. Extract source.zip. In the folder containing the root
Cargo.toml, extract PandaMart-v8-build-assets.zip so you have
build-assets\pandakea\manifest.csv and 00.png through 661.png.
Open PowerShell there and run

    $env:PANDAKEA_PHOTOS = (Resolve-Path .\build-assets\pandakea).Path
    cargo build --locked --release -p phonemod

The result is target\release\phonemod.dll. Name it phonemod.asi in
VISE's plugins folder. Keep only one copy of the mod loaded. The
Linux workspace is experimental and has not been verified in a Linux
game session.
