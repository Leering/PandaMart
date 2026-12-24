# PandaMart v8

[**Full install ZIP**](https://github.com/Leering/PandaMart/releases/download/v8/PandaMart-v8.zip) · [Release notes](https://github.com/Leering/PandaMart/releases/tag/v8) · [View the showcase](https://Leering.github.io/PandaMart/)

PandaMart runs in offline story mode on Windows. It is a VISE plugin and needs VISE 0.9.8 or newer. VISE is a separate download. It is not part of the ZIP. Keep one copy of PandaMart only.

## New players

Use your own game and stock [VODKA](https://github.com/skuza-oss/vodka), with game build 1794606036. If you have the old ready-to-run edition, keep it separate. That edition already includes the mod.

1. Close the game and back up your saves.
2. Install [VISE](https://github.com/letilav0/VISE) 0.9.8 or newer as its own page describes.
3. Start the game once and check that VISE runs.
4. Extract [PandaMart-v8.zip](https://github.com/Leering/PandaMart/releases/download/v8/PandaMart-v8.zip).
5. Copy its `plugins` folder into the folder that contains `vise_core.dll`. Merge the folders if asked.
6. Start story mode and open the phone.
7. Highlight PandaMart and press **A**.

Check these paths in the folder that contains `vise_core.dll`:

- `plugins\phonemod.asi`
- `plugins\pandamart.ini`
- `plugins\catalog\`

VISE loads PandaMart. You do not need VODKA's Native mods switch, and you do not enable PandaMart in the Mods tab.

The ZIP includes the settings, 272 catalog photos and the matching source. All 662 furniture photos are in the plugin file. On NVIDIA systems, stock VODKA checks its driver profile at startup and writes the shader heap setting if needed.

## Updating from v7 or older

Older versions were a file such as `phonemod-v7.dll` in the `mods` folder beside `vodka.exe`. v8 does not start from there. Everybody takes the full ZIP.

1. Close the game. Back up your game saves, `mods\phonemod-saves` and `mods\pandamart.ini`. Leave your saves in place.
2. If you do not have VISE 0.9.8 or newer, install it.
3. Move older PandaMart files (`phonemod*.dll` or `phonemod.asi`) out of your mods folders, or disable them in VODKA's **Mods** tab. Leave other mods alone.
4. Extract [PandaMart-v8.zip](https://github.com/Leering/PandaMart/releases/download/v8/PandaMart-v8.zip).
5. Copy its `plugins` folder into the folder that contains `vise_core.dll`.
6. To keep your settings, copy `mods\pandamart.ini` over `plugins\pandamart.ini`.
7. If you have `mods\phonemod.ini`, copy it into `plugins`.

Do not move `phonemod-saves`. PandaMart finds `mods\phonemod-saves` by itself and keeps using it. Your homes, money and businesses do not change. Missing prices use the new defaults.

After step 6, PandaMart no longer reads `mods\pandamart.ini` or `mods\catalog`. You can delete those two once the game runs.

If a v7 file stays enabled, it runs beside v8. Two copies can hide map markers and interfere with the phone.

[Installation help](PandaMartDLL/README.txt) covers saves, VISE, ViceHook and the target game build.

## What's new in v8

- **Your own home.** Draw a home of up to five floors, preview it on a building plot and buy it. Open **Services → Design office** for directions to the Vice Seven lobby. At the scale model, hold **Y** (**F** on keyboard by default). Drawing is free.
- **Private office.** Open **Services → Private office** for Mina Park, your personal assistant. Invite a guest and host a house party, car show, island reception or yacht party. Meetings open storefront discounts and a private car auction.
- **The Motor Gallery.** $2,500,000 by default. Three floors of turntables show cars from your garages. Take the lift at Sunrise Premium Autos. It is for display only.
- **VISE plugin.** PandaMart now places its hooks through VISE. Your saves, settings and prices carry over.
- **Two new homes.** Starfish Island Mansion, $3,250,000, and Lake Tallaloko Bungalow, $325,000, by default.
- **Car at my door.** Set a destination, then choose it in Mina's office inside a home you own. Leave home within three minutes.
- **Fixes.** A Jubilee delivered without its parts is repaired from its factory preset. The Submersible shows as Unavailable and you are not charged. It is unavailable in this game build.

### Your own home

| Building plot | Price | How to get there |
| --- | ---: | --- |
| Watson Bay | $850,000 | By road |
| West Key | $1,700,000 | By boat or helicopter |

You also pay for each square metre of all floors and the garage, $2,500 by default. Upper floors, Light marble and furniture add to the price. The page on your phone shows the full price. You can own one home on a plot.

Known limits of drawn homes:

- A bed in your own home does not save the game yet. Save elsewhere.
- Pandakea furniture cannot be placed in a home you draw yet.
- After loading, the game can place you away from your home.
- All floors have the same outline.
- A house has at most 24 lamps, so a large one can have unlit rooms and halls.
- The lobby model of a large house can show only its lower floors. Some furniture is not on the model. The home on your plot has all of it.

If the game closes while your home loads, the next start builds it again. After two such starts in a row, hold **Y** at the plot to build it. Your home and money stay in your save.

## Included from v7

- **Walking on board.** The game handles walking, sprinting and turning on equipped decks of the cruise ship. The floor travels with you.
- **Lift rides.** The lift waits for your footing to settle before moving.

**Cruise ship beta. No refunds.** Some rooms and routes are unfinished. To use the previous walking controls, add `PHONEMOD_CRUISE_NATIVE_WALK=0` to `plugins\phonemod.ini` and restart the game.

## Included from v6.8

- **Smoother sailing.** The hull, decks and crew stay in sync when the game skips an update. You should feel fewer jolts while walking, sprinting or turning on board.
- **Fewer stalled trips.** If the ship stops making progress while you're far from the helm, the captain can resume the trip after checking for open water and obstacles.

## Included from v6.7

Your itinerary is your business. Our couriers have also been reminded which way the exit is.

- **Vehicles** — PandaMart removes six known tracker types from verified purchases, including boats and hangar pickups. It rechecks after factory presets. For a vehicle you already own, request it again.
- **Private Panda Island** — The vault can pay into an empty BuckMe account. Pending deposits are checked before cash is cleared, including on reload. Couriers turn to face the exit after dropping off the bags.

## Included from v6.6

We put the driver, the tailor and the medics under **Services**. From **Vehicles**, press **LB** twice to get there.

- **Private transport** handles free car and helicopter pickups. Set a waypoint, then call a chauffeur from the roadside or a helicopter from open ground. For a flight, pick a destination at least 100 m away. Follow the pickup marker and hold **Y** to board.
- **PandaMed Platinum** costs $500,000 once by default. Pick your main home, then open **Services → Medical cover**. Taking fresh damage on foot at 35% health or less can bring up to six armed medics by helicopter or armored truck. If you see **Meet the armored truck outside**, leave the building. You have 45 seconds from ground dispatch to board. After a truck drop-off at your front door, stay there for a few seconds to go inside or walk away to stay outdoors. Your wanted level can follow you home.
- **Arms dealer** brings **Arms & Atelier** to your street. Stand near a road on foot and choose **Call dealer**. When the truck parks, hold **Y** at the driver's window to browse weapons, ammunition, suit jackets, trousers and watches. Press **A** to review the price before you confirm. If the truck can't park, try another street.
- **Clear the Road** can staff up to 20 posts. Patrols hold their corners as you approach, and reserve units check your return lane before setting up during a U-turn. Coverage varies by street.
- **Payments** include fixes for shared balances and partial refunds. If you're unsure an order went through, check your inventory and balance before trying again.

**Cruise Ship Beta** gets changes to walking on deck. Some turns are still uneven and interiors and textures are unfinished. Back up your save before buying. No refunds.

## Included from v6.5

- **Pandakea** has 662 photographed items across 124 departments. Preview, rotate and place furniture in a home you own. You pay when you confirm. Move supported upgrades or put them in storage and bring them back for free.
- **BuckMe** checks large balances and business payouts after sleep and reload. Buying a sandwich to prove you have money was never company policy.
- **Helicopter pickups** can use your purchased Panda Key helipad.
- **Languages.** There are 13 language catalogs. Some department names and descriptions remain in English.

## Included from v6

**Panda Key Private Island** starts at $8,500,000 under **Homes**. Buy each upgrade separately.

| Upgrade | Default price | What you get |
| --- | ---: | --- |
| Mansion | $3,500,000 | Glass-fronted villa and a place for the vault |
| Helipad | $350,000 | A raised pad and an updated landing marker |
| Private dock | $250,000 | A pier with a walkable approach |
| Roving security | $450,000 | Three contractors patrol separate routes |
| Workout area | $150,000 | Both kettlebells, treadmill and bench press |

The first four upgrades unlock **Sell all stock (-20%)**. The gym is optional. The sale pays 80% of the buyer price before distance bonuses. Wait in the mansion hall to see the couriers carry each bag into the vault. Hold **Y** at the back of the vault to deposit into BuckMe. Excess stays in the vault.

- **Pets** has its own tab. Cats and dogs can live at any regular home. Other available animals require an upper or luxury home.
- **Buy PandaMart** under Businesses for $500,000,000. The default dividend is $2,500,000 per in-game day.
- **Set waypoint** on a location page to mark its entrance. Find Vice Seven Condo at the ground-floor lobby.
- **Close** dismisses the floating list. Lifts move the weights, and pilots search farther out at your destination.
- **Bodyguards** leave when dismissed or unpaid. Your Panda Key patrol keeps its own roster.

## Cars work but businesses stay unavailable

If `phonemod.log` says `business: off`, close the game. Restart with only PandaMart enabled and try the coffee shop. If it works, turn the other mods back on one by one. If it still fails, share a fresh log with personal details removed. Keep your save.

## ViceHook

Standalone ViceHook is optional. PandaMart v6.5 used ACDevkit ViceHook 0.3.5 in testing. If a startup warning names ViceHook, save `phonemod.log`, close the game and disable the standalone copy named in the warning. Keep VISE's own bridge in place.

## Included from v5.2

The two v5.2 homes include a map marker and two photos. Choose **Customize** for a wardrobe, housekeeper and gym equipment. Set a property as your main home to use its cash stash.

| Home | Price | Getting inside |
| --- | ---: | --- |
| [Star Point House](img/504d4805.png) | $1,650,000 | Hold **Y** at the villa's front doors. Take the stairs to the roof. The glass door opens for the owner. |
| [Little Cuba Upstairs](img/504d4806.png) | $65,000 | Take the courtyard stairs and hold **Y** at the south apartment on the upper balcony. The previous tenant left the computer. |

## Included from v5.1

- **Two new Empire yards** — Once you own a business, open **Drugs → Empire** to find Westline Warehouse ($2,400,000) and Northwood Sawmill ($3,000,000). When stock is ready, walk to the outdoor marker without carrying any stock and hold **Y** at the **Load** prompt. Each site has six upgrades. Buy equipment, staff and security on the listing, then open **Upgrades** for Bulk supplier, Premium product and Bigger stockroom.
- **Business income while you sleep** — Time spent sleeping now counts toward each legal business's daily BuckMe deposit. If a full day of earnings comes due overnight, PandaMart processes the deposit before the bed saves your game.
- **Party Boat** — The cruise ship slows to a maximum of 7.5 m/s with Party Boat installed to help the dancers stay on deck during turns. Without the upgrade the limit stays at 12 m/s. The [cruise ship is still in beta](#cruise-ship-beta).

**Known issue with large BuckMe balances** — After an Empire sale, the game can show an account limit warning even when the payment went through. Check your balance before trying again. The $1 billion cap still applies.

## Also included from v5

- **Aircraft** — Buy **Homes → Garages → Northern Airfield & Hangar** for $1,500,000. Buy a supported plane or helicopter under **Vehicles**. On foot at the Northern Airfield marker, open its listing and choose **Request aircraft**. Aircraft use the hangar instead of a road garage. The same deed covers runway trespassing at Vice City Airport while you have no wanted level and no mission is active. Existing stars and other crimes still count.
- **Three homes** — Gellhorn Motor Lodge ($35,000), East Grace House ($395,000) and Vice Seven Sky Loft ($1,800,000) join the catalog. Open **Customize** for each home's upgrades. Watson Bay House owners can also try the gate or yard entrance. Hold **Y** at the prompt.
- **Private properties** — PandaMart clears ambient occupants from owned rooms and their immediate grounds as you visit. Hired teams, companions, police and mission characters stay. Delights Cabaret now uses the same automatic rule. At Gellhorn, use the marked front doors facing the parking lot.
- **Seven new businesses** — Legal businesses automatically deposit full days of earnings into your unlocked BuckMe account. Hold **Y** on site to collect early. If the bank is full, the business holds up to two days of earnings, or four with the Night safe.
- **Vehicle removal** — In **My Vehicles**, refresh the parked list and check the garage and serial before choosing **Review removal**. **Remove permanently** cannot be undone and pays no refund.
- **Custom prices** — Edit `[vehicles]` and `[garages]` in `plugins\pandamart.ini` while the game is closed. Use a model name such as `bmx = 1234` or `mammatus = 7654`. Use `default` for a model's regular price. Older settings files still work.

### Home gyms

Select a home you own and open **Customize**. You keep gym equipment you paid for in earlier versions.

| Home tier | Available equipment |
| --- | --- |
| Budget, including Little Cuba Upstairs and Gellhorn Motor Lodge | One 35 lb kettlebell |
| Mid-range, including East Grace House | 35 lb kettlebell and treadmill |
| High-end, including Star Point House and Vice Seven Sky Loft | 35 lb and 53 lb kettlebells, treadmill and bench press with barbell |

Pegassi Penthouse includes its original gym. You can add the bench press separately. Vice Seven Condo now uses mid-range pricing. Previously purchased equipment stays available.

### Cruise ship beta

**$15,000,000 in game. No refunds.** Interiors and textures are incomplete. Some routes are unfinished, and movement can be uneven while the ship turns. Back up your save before buying.

Open **Vehicles → Boats → Cruise ship** and choose **Go aboard**. Choose one of six destinations or set a map waypoint and select **Sail to waypoint**. The captain may stop short in shallow water. Use the left stick to walk, the right stick to look and **Y** at the lift prompts. Select **Go ashore** to return to the Dalton Island jetties.

Optional upgrades include **Private Security** ($2,000,000), **Party Boat** ($500,000) and **Cash Stashes** ($250,000). Stash points near the helm, deck 4 lifts and deck 3 stores share your home stash balance.

## Help

If PandaMart cannot start, a small window says why and the game runs on without it.

| Message says | What to do |
| --- | --- |
| It needs VISE 0.9.8 or newer | Install or update VISE, then start the game again. |
| Its file is in the wrong folder | Move the file to VISE's `plugins` folder. Its name must end in `.asi`. |
| The installed VISE does not fit | Update VISE and PandaMart. Your homes, money and businesses stay in your save. |

- **No message and no app?** Look for `phonemod: on after` in `phonemod.log`. If it is there, check that only one PandaMart file is loaded. Then check which grid page VISE gave the app. Remove any old `LARP_SHOP_PHONE_GRIDAPP=0` line in `phonemod.ini`.
- **Where is the log?** `phonemod.log` is in the folder that holds `phonemod-saves`: `plugins` for a new install, `mods` after an update.
- **Reporting a problem?** Copy `phonemod.log` before you restart, because each start writes a new one. Include `vise.log` from the same launch. Remove personal details before sharing.

## Earlier versions

**v7** · [Full install ZIP](https://github.com/Leering/PandaMart/releases/download/v7/PandaMart-v7.zip) · [DLL update](https://github.com/Leering/PandaMart/releases/download/v7/phonemod-v7.dll) · [Release notes](https://github.com/Leering/PandaMart/releases/tag/v7) · [Source](https://github.com/Leering/PandaMart/archive/refs/tags/v7.zip) · [Build assets](https://github.com/Leering/PandaMart/releases/download/v7/PandaMart-v7-build-assets.zip)

**v6.8** · [Full install ZIP](https://github.com/Leering/PandaMart/releases/download/v6.8/PandaMart-v6.8.zip) · [DLL update](https://github.com/Leering/PandaMart/releases/download/v6.8/phonemod-v6.8.dll) · [Release notes](https://github.com/Leering/PandaMart/releases/tag/v6.8) · [Source](https://github.com/Leering/PandaMart/archive/refs/tags/v6.8.zip) · [Build assets](https://github.com/Leering/PandaMart/releases/download/v6.8/PandaMart-v6.8-build-assets.zip)

**v6.7** · [Full install ZIP](https://github.com/Leering/PandaMart/releases/download/v6.7/PandaMart-v6.7.zip) · [DLL update](https://github.com/Leering/PandaMart/releases/download/v6.7/phonemod-v6.7.dll) · [Release notes](https://github.com/Leering/PandaMart/releases/tag/v6.7) · [Source](https://github.com/Leering/PandaMart/archive/refs/tags/v6.7.zip) · [Build assets](https://github.com/Leering/PandaMart/releases/download/v6.7/PandaMart-v6.7-build-assets.zip)

**v6.6** · [Full install ZIP](https://github.com/Leering/PandaMart/releases/download/v6.6/PandaMart-v6.6.zip) · [DLL update](https://github.com/Leering/PandaMart/releases/download/v6.6/phonemod-v6.6.dll) · [Release notes](https://github.com/Leering/PandaMart/releases/tag/v6.6) · [Source](https://github.com/Leering/PandaMart/archive/refs/tags/v6.6.zip) · [Build assets](https://github.com/Leering/PandaMart/releases/download/v6.6/PandaMart-v6.6-build-assets.zip)

**v6.5** · [Full install ZIP](https://github.com/Leering/PandaMart/releases/download/v6.5/PandaMart-v6.5.zip) · [DLL update](https://github.com/Leering/PandaMart/releases/download/v6.5/phonemod-v6.5.dll) · [Release notes](https://github.com/Leering/PandaMart/releases/tag/v6.5) · [Source](https://github.com/Leering/PandaMart/archive/refs/tags/v6.5.zip) · [Build assets](https://github.com/Leering/PandaMart/releases/download/v6.5/PandaMart-v6.5-build-assets.zip)

**v6** · [Full install ZIP](https://github.com/Leering/PandaMart/releases/download/v6/PandaMart-v6.zip) · [DLL update](https://github.com/Leering/PandaMart/releases/download/v6/phonemod-v6.dll) · [Release notes](https://github.com/Leering/PandaMart/releases/tag/v6) · [Source](https://github.com/Leering/PandaMart/archive/refs/tags/v6.zip)

**v5.2.1** · [Full install ZIP](https://github.com/Leering/PandaMart/releases/download/v5.2.1/PandaMart-v5.2.1.zip) · [DLL update](https://github.com/Leering/PandaMart/releases/download/v5.2.1/phonemod-v5.2.1.dll) · [Release notes](https://github.com/Leering/PandaMart/releases/tag/v5.2.1) · [Source](https://github.com/Leering/PandaMart/archive/refs/tags/v5.2.1.zip)

**v5.1** · [Full install ZIP](https://github.com/Leering/PandaMart/releases/download/v5.1/PandaMart-v5.1.zip) · [DLL update](https://github.com/Leering/PandaMart/releases/download/v5.1/phonemod-v5.1.dll) · [Release notes](https://github.com/Leering/PandaMart/releases/tag/v5.1) · [Source](https://github.com/Leering/PandaMart/archive/refs/tags/v5.1.zip)

**v5** · [Full install ZIP](https://github.com/Leering/PandaMart/releases/download/v5/PandaMart-v5.zip) · [DLL update](https://github.com/Leering/PandaMart/releases/download/v5/phonemod-v5.dll) · [Release notes](https://github.com/Leering/PandaMart/releases/tag/v5) · [Source](https://github.com/Leering/PandaMart/archive/refs/tags/v5.zip)

**v4.1** · [Full install ZIP](https://github.com/Leering/PandaMart/releases/download/v4.1/PandaMart-v4.1.zip) · [DLL update](https://github.com/Leering/PandaMart/releases/download/v4.1/phonemod-v4.1.dll) · [Release notes](https://github.com/Leering/PandaMart/releases/tag/v4.1) · [Source](https://github.com/Leering/PandaMart/archive/refs/tags/v4.1.zip)

[Download v4](https://github.com/Leering/PandaMart/releases/tag/v4) · [Download v3.2](https://github.com/Leering/PandaMart/archive/refs/tags/v3.2.zip) · [Download v3.1](https://github.com/Leering/PandaMart/archive/refs/tags/v3.1.zip) · [Download v3](https://github.com/Leering/PandaMart/archive/refs/tags/v3.zip)

- **Workouts** — Press **F** or **Y** at your kettlebell and follow the prompts. Restart the game first if an older version left you stuck.
- **Boat delivery** — Request near clear water and follow the marker. PandaMart checks nearby water if ScooterBros leaves your boat on land.
- **Property access** — Hold **Y** or **F** at the Pegassi Penthouse terrace doors to return inside. RASPUTIN's vacation home has a garage and an optional wardrobe.
- **Payments** — Before you unlock BuckMe, only spendable cash counts. PandaMart supports balances up to $1,000,000,000 in BuckMe. Keep `phonemod-saves` with your game saves to preserve balances above $400,000.
- **Registration** — If a purchased car still shows as stolen, request it in **My Vehicles** and stay beside it for a few seconds. Each shop decides which models it accepts.

## Download checksums

| File | SHA-256 |
| --- | --- |
| `PandaMart-v8.zip` | `2d94928f734d1322f9f81bba1fbfa65606c979722c25d1f4d044420919123a99` |
| `PandaMart-v8-build-assets.zip` | `2d1370ee50d5efaf471cb235e96ac42573802062934e30992f5cd3dd81d1d619` |

[SHA256SUMS.txt](PandaMartDLL/SHA256SUMS.txt) lists the files inside the full ZIP.

## Source and licences

[Browse the v8 source](https://github.com/Leering/PandaMart/tree/v8) or [download the source ZIP](https://github.com/Leering/PandaMart/archive/refs/tags/v8.zip), including build scripts and shaders. To rebuild the plugin with all 662 furniture photos, also download the [build assets](https://github.com/Leering/PandaMart/releases/download/v8/PandaMart-v8-build-assets.zip) and follow the [rebuild instructions](PandaMartDLL/README.txt). Players can skip the build assets.

- Leering holds the 2026 copyright on PandaMart's own files and licenses them under the MIT licence.
- VODKA, larp and VIctory use GPL-3.0-or-later. The combined work is covered by the GPL.
- Thanks to the contributors behind the [language catalogs](https://github.com/Leering/PandaMart/pull/1), [ViceHook startup](https://github.com/Leering/PandaMart/pull/2), [PengVIn source support](https://github.com/Leering/PandaMart/pull/11) and [BuckMe business payments](https://github.com/Leering/PandaMart/pull/14).
- The wardrobe interface draws on [VISE](https://github.com/letilav0/VISE) and its catalog derives from [Kerosene](https://github.com/ACDevkit/Kerosene).
- See the [full credits and licence notices](PandaMartDLL/NOTICE.txt).
