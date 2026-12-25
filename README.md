# Stratavale

A voxel sandbox game written in Rust (wgpu + winit).

## Run

```powershell
cargo run --release
```

The built program is `target\release\stratavale.exe`.

On the title screen choose **Worlds**, then **Create new world**: give it a
name, a seed (a number or any word; empty means random) and a game mode.

## Saving

Worlds save every minute, on "Save and quit to title", and when you close the
window. They are stored in the `saves` folder next to `Cargo.toml`.

## Playing together on a local network

Up to 4 people can play in one world, on machines on the same network.

1. One person opens a world, presses Esc and chooses **Open to LAN**. The menu
   then shows the address of the machine. The first time, Windows Firewall may
   ask whether to let the game through: allow it for private networks.
2. The others choose **Play on LAN** on the title screen, type a name and pick
   the game from the list. If it does not show up, type the address instead.

- Everyone needs the same version of the game.
- The world is on the host's machine and stays open while they play. Menus do
  not pause it. When the host leaves, everyone goes back to the title screen.
- Each guest has their own backpack, health, coins, home and goals. The host's
  save keeps them by name, so use the same name to get your things back.
  Nothing else checks who someone is, so only open a world to people you trust.
- The colony, chests, vehicles and weather belong to everyone. Only the host
  changes the mode, weather and time.
- The night passes only once everyone alive is in bed. Jump to get up again.
- Someone else can ride along on a cart, boat or balloon that has a driver.
- Players cannot hurt each other.
- Only addresses on a local network are answered or called, not the internet.
  The game uses TCP and UDP port 27430.

## Settings

Open **Settings** from the title screen or the pause menu: view distance, mouse
speed, field of view, VSync, shadow quality (Off, Low, Medium, High, Ultra),
head bob, clouds, day and night, sound volume, music volume and **Controls**,
where every key can be changed. A volume of 0 turns that sound off.

## Controls

| Key | Action |
| --- | --- |
| Mouse | Look |
| W A S D | Move |
| Q | Drop one of the held item |
| Space | Jump / swim up / fly up |
| Left Shift | Creep (quiet and slow), fly down |
| Left Ctrl | Sprint |
| F, or Space twice | Toggle flying (creative only) |
| Left mouse | Break block (hold in survival), hit an animal |
| Right mouse | Place block, fill or empty a bucket, draw a bow, fire a musket, get on a cart or boat |
| Middle mouse | Pick the block you look at (creative) |
| 1-9, mouse wheel | Choose a hotbar slot |
| E | Inventory (creative) or backpack (survival); drag items to move them |
| L | Headlamp |
| C | Recipe book |
| Esc | Pause menu / close a screen |
| F3 | Change view: first person, from behind, from the front |
| F11 | Fullscreen |

## Modes

- **Creative:** every block, never runs out, breaks instantly and leaves nothing
  lying about, flying, no damage.
  The catalogue is sorted into tabs: Blocks, Nature, Food, Gear and Parts.
- **Survival:** start with an empty bucket. Broken blocks drop on the ground;
  walk close to pick them up. Placing uses them up.
  Falling, drowning, lava and cactus hurt. Health comes back after a few
  seconds while you are fed.

You can switch mode from the pause menu.

## World

- Fourteen kinds of country: ocean, beach, plains, meadow, forest, autumn wood,
  taiga, jungle, swamp, savanna, desert, badlands, snowfield and mountains.
  Only worlds made from 2.3 on have the newer ones; saved worlds keep their land.
- A full day and night takes 10 minutes, with sun, stars, shadows and a moon
  that goes through its phases over 8 days.
- Snow keeps falling in snowy country, which lies in cold regions and on high
  peaks, well away from deserts. Worlds saved before 1.6 keep their old land.
- Weather changes by itself: clear, rain, thunderstorm (with lightning) and
  snow. Snowfall settles on the ground and melts afterwards. No rain or snow
  falls in the desert.
- Buckets carry water and lava: right click a source block to fill an empty
  bucket, and right click again to pour it out.
- Water and lava flow. Water turns a lava source into slate and flowing lava
  into stone. Two water sources side by side refill the gap between them.
- In creative, the pause menu can change the weather and skip the time.

## Plants and animals

- Grass tufts and flowers grow on grassland. Leaves are see-through, and
  leaves and plants move in the wind, more strongly in rain and storms.
- Pigs, cows and deer live on grass, rabbits on grass and snow, and bears on
  snow. The sea has animals of its own (see Under the sea). A bear is calm until you hit it, then it bites back
  (survival only).
- In survival, gauges in the lower left show health, food and, under water, breath.

## Crafting

Only planks, sticks and a workbench can be made by hand; everything else needs
a station. Work takes a second or so, shown by a progress bar, and the screen
says which slot the result went to. It carries on if you close the book, as long
as you stay by the station.

Press **C**, or right click a workbench, furnace or anvil (hold Shift to build
against one instead). The recipe book shows what you have, what is missing and
where to find it, and can pin one recipe to the screen.

Start by punching a tree: wood to planks, planks to a workbench, then a wooden
pick. Rock gives nothing without a good enough pick:

| Pick | Also gets |
| --- | --- |
| Wooden | Stone, coal |
| Stone | Copper ore |
| Copper | Iron ore |
| Iron | Lumen crystal |

Axes chop wood faster. One lump of coal heats eight smelts.

**Storage chests** are made from 8 planks at a workbench. Right click one to
open its 27 slots and drag stacks in or out (hold Shift to build against it
instead). A chest with anything in it cannot be broken.

In survival a checklist leads through the first steps (turn it off under
Settings), and achievements are listed in the pause menu.

## Under the sea

The ocean floor has coral reefs, kelp forests, meadows of sea grass, glowing
polyps and clams with a pearl inside. Old worlds get them too;
what you built or dug stays as it was.

- **Animals:** shoals of reef fish and blue tangs, angelfish, seahorses,
  turtles, jellyfish (they sting), rays, dolphins that leap, whales, and sharks,
  which come for swimmers within 7 blocks.
- **Diving:** with your head under, you swim where you look. Space rises, Shift
  sinks.
- **The sunken kingdom:** towns lie on the deep floor. Out at sea, by boat or
  swimming, you are told which way the nearest lights are, up to 220 blocks
  off. The palace is a glass dome full of air; swim up through the pool in the
  middle of its floor. Its chest holds treasure once.
- **Sea people** live round the towns. Right click one with a pearl in your
  pack to trade it. They cannot be hurt.

Diving gear works as long as you carry it:

| Gear | Made from | Does |
| --- | --- | --- |
| Diving mask | 2 glass, 1 hide, 1 rope | Clear view, nearly twice as far |
| Air tank | 6 copper, 2 iron (anvil) | Air lasts 150 seconds instead of 10 |
| Flippers | 3 hide, 2 rope | Swim 45% faster |
| Diving suit | 5 hide, 4 cotton, 2 rope | Water does not chill you; bites and stings do half |

## Spawn eggs

Creative has an **Eggs** tab with one egg for every animal. Right click with it
to hatch the animal where you point (eggs of sea animals go into water). Animals are
still not saved, and wander off when you travel far.

## Hunting

Deer and rabbits run from anyone they hear: sprinting carries furthest, walking
less, and creeping (Left Shift) or standing still lets you get close.

- **Bow:** 3 sticks and 2 rope (rope is 3 tall grass, by hand). Hold right mouse
  to draw and let go to shoot. Arrows drop over distance. Those that miss can be
  picked up again, and about half of those that hit.
- **Musket:** 5 iron ingots and 3 planks at an anvil. Right click fires, then it
  takes a few seconds to load while you hold it. A ball fells a bear at close
  range but weakens with distance. The bang sends every animal running and keeps
  them away from there for a while.
- **Powder and shot:** saltpetre ore (deeper caves, copper pick) and coal make
  gunpowder; gunpowder and a copper ingot make musket balls.
- **Hides:** deer, cows and bears leave them. Four and a rope make a fur coat,
  warmer than the cotton one.

## Colonies and trade

Walled colonies stand on level ground, one at most in every 192 blocks or so.
Each has a square, seven shops, four living quarters with beds and a job board,
and is one of three trades: farmers (thatch, a rail fence and a windmill), fishers
(boardwalks, blue tile and a lighthouse) or miners (stone walls, rusted roofs
and a smokestack). On open ground it is built as its trade builds; in hill
country it is cut stone under slate, in desert and badlands pale flat-roofed
houses, and in woodland a log palisade with roofs of thatch and boughs. **Only worlds made from
2.3 on have them.** Arriving in a world you hear which way the nearest one lies;
the pause menu always says.

| Shop | Sells |
| --- | --- |
| Seed seller | Seed and produce to plant |
| Greengrocer | Vegetables and food |
| Armourer | Bows, muskets, shot and coats |
| Outfitter | Picks, axes and other gear |
| Engineer | Lifts, engines, wheels, seats and vehicle parts |
| Builder | Walls, roofs, doors and lamps |
| Broker | Nothing: buys anything at the full price |

- **Shops:** right click the keeper. Click goods to buy a bundle, or a stack in
  your backpack to sell up to ten of it. A shop pays the full price for what it
  deals in and less for the rest.
- **Prices:** a colony pays little for what it has plenty of and well for what
  comes from elsewhere. Selling a lot of one thing brings its price down for a
  few days. Seed is cheap in its growing season.
- **Job board:** three requests a day, paid better than the shops pay.
- **Neighbours:** right click one to hear of another colony. At night everyone
  walks home, opening doors and shutting them behind them, and sleeps. The
  shops are shut until morning.

Coins are only a number; they take no room. There is no reputation or bounty
yet, so nobody minds what you take or break.

## Balloon

Make one at an assembly bench from 24 canvas, 8 rope and 2 lumen, set it down
with the right button and right click to climb in.

| Key | Does |
| --- | --- |
| Space | Climb |
| Shift | Sink; once down, a fresh press gets out |
| W S A D | Drive and turn while in the air |

The burner takes coal from your pack or the basket's 9 slots (Shift and right
click to load it): one piece lasts 45 seconds aloft, half that while climbing.
Without coal the balloon settles down softly. From the air, colonies within 320
blocks are called out with their direction.

## Your own colony

Make a job board (6 planks and 2 sticks at a workbench), set it down away from
the other colonies and right click it.

- **Room:** a bed within 20 blocks of the board, under a roof with a lamp near
  it, that is not your own.
- **Food:** 3 pieces for each mouth, the newcomer's included, in chests within
  16 blocks of the board.
- **Each day** everyone eats one piece of food and burns one unit of fire (two
  in the snow season). Coal and logs give 4 units, planks 1. Someone who goes
  without does no work, and leaves after 3 days.
- **Work** goes into the same chests, wherever you are:

| Job | From | Brings in each day |
| --- | --- | --- |
| Farmer | camp | Crops from up to 16 planted cells; nothing in the snow |
| Hunter | camp | Meat, and a hide every other day |
| Miner | village (3 people) | Coal, stone, and copper or iron ore |
| Cook | village | Smokes meat and bakes potatoes |
| Crafter | township (6 people) | Smelts ore, or saws planks |

A township also gets half as much again done. Up to 10 people live in one
colony, and you can have one colony. Breaking its board breaks it up.

## Bandit camps

Rough stockades with tents, a lookout and a loot chest, well away from colonies
and from where you first wake. **Only worlds made from 2.3 on have them.**

- Three bandits come at you with knives and two shoot bows, one from the
  lookout. They see far; crouch to get close. They give up if you run well away.
- Fight with your hands, a bow or a musket. Each leaves an arrow and some meat.
- The chest opens only once the whole camp is down: iron, powder, shot, arrows,
  coins and either a musket or a copper engine. A cleared camp stays empty.
- A colony's job board offers 120 coins for the nearest camp and says which way
  it lies.
- Left alone, they stroll about their camp.
- In creative they do not attack, and the chest is open.

### Raids

About one dusk in three, four raiders set out against your home (the bed, if
you are within 80 blocks of it) or else a colony you are near.

- At home they take up to three stacks from the chests round the bed and run.
  Beat all of them before they get away to have it back.
- At a colony the shops shut until the next day if raiders get in. Drive them
  off first and the colony gives you 60 coins.

## Bed

3 planks and 3 cotton at a workbench, or buy one from a builder. Right click it
to make it home: you wake there after dying. When it is dark and no bandits are
about, the same click lies you down: you watch the sleeper a moment, the screen
darkens and it is morning. Breaking the bed forgets the home.

## Building blocks

The Decor tab in creative and the Build tab of the recipe book hold walls
(brick, stone brick, slate, plaster, timber frame, concrete, plates), roofs
(clay and blue tile, thatch, tin, solar panels), crates, barrels, lanterns,
pipes, paving and **doors** (right click to open and shut; a shut door blocks
only the side of its cell the plank stands on).

Chests, doors, beds and machine parts face by the way you are looking when you
set them down: a seat or an engine faces the way you do, a chest turns its front
to you.

## Carts, boats and machines

Make an assembly bench (20 planks and 4 iron ingots at a workbench) to build
them beside it.

- **Cart:** 16 planks, 4 rope and 2 wooden wheels. Set it on the ground and
  right click it with a cow close by to hitch the cow. The cow eats tall grass,
  corn, greens or rice from the hold or your pack. Without a cow it can only be
  pushed slowly. Gravel and planks are fast going; snow and rain-soaked ground
  are slow.
- **Rowing boat:** 12 planks. Set it on water and right click to get in. It is
  rowed stroke by stroke, glides on after you stop, turns on one oar and drifts
  with running water.
- **Motor boat:** 12 planks, an engine and a propeller. Much faster, but the
  engine burns coal from the hold or your pack (one lump lasts 45 seconds; free
  in creative).

Hulls bob and lean on the water. Near you the water is simulated: hulls, oars
and screws raise waves that travel, bounce off banks and rock other boats.

W and S drive, A and D steer, and Shift gets off. Shift and right click opens
the hold (27 slots on a cart, 18 on a boat). A long fall cracks a vehicle: right
click it with planks to mend it. Three left clicks pack up an empty, mended one.
Vehicles and their loads are saved with the world.

### Building your own

1. Put down a **build lift** (4 planks and 3 iron ingots at a workbench). With an
   empty hand or the wrench, right click raises it a block (up to 4) and Shift +
   right click lowers it, with everything on it.
2. Build on top of it: a deck, a **driver seat** (required, and its arrow is the
   front), **engines**, **drive wheels** (arrow along the front to roll),
   **steering pivots** beside the wheels that steer, **propellers** and
   **passenger seats**.
3. Take the **wrench**. Click an engine, then each wheel or propeller it drives.
   Click the driver seat, then each pivot. Orange lines show the couplings;
   clicking a coupled part again undoes it.
4. Break the lift. The structure becomes one machine (at most 256 blocks, 8 out
   from the lift) and drops to the ground.
5. Right click the driver seat to drive. Right click a passenger seat to ride;
   Shift + right click one to seat the nearest animal, or let it off.
6. To change it, set a lift near and right click it with nothing on it: the
   machine comes back as blocks, couplings and all.

An engine only works when coupled, and a machine only turns with a coupled pivot
(or a coupled propeller). Wheels roll it on land; a propeller under water drives
it as a boat. Engines burn coal. **Copper** and **iron** engines are upgrades:
stronger, and they raise the top speed. More engines go faster, heavier builds
slower. Wood floats and stone sinks, so build hulls of planks. You cannot stand
on a machine while it moves, and it takes no damage.

Parts, at a workbench or anvil: wrench 2 iron ingots; steering pivot 2 iron and 2
planks; passenger seat 3 planks and 1 cotton; engine 4 iron and 2 copper ingots;
copper engine an engine and 4 copper; iron engine a copper engine and 5 iron;
propeller 3 copper; drive wheel 4 planks and 1 iron; driver seat 4 planks.

## Speed

`stratavale --bench` times frames off screen (add `--distance N`). Shadows cost
the most; lower them in Settings if the game is slow.

## Seasons and farming

A season is seven days: summer (hot and dry), rainy, cool (dry and mild), then
snow. Creative can jump ahead from the pause menu.

Make a **hoe**, right click grass or dirt to make a bed, then right click the bed
while holding a crop to plant it. Wild seed turns up when you break tall grass.
A crop needs water within four blocks (or rain) and light, and ripens in about a
day. Unripe plants only give back what you planted.

| Season | Crops |
| --- | --- |
| Summer | Corn, pumpkin, watermelon, long bean, morning glory, cotton |
| Rainy | Rice, chili, eggplant, lemongrass, cotton |
| Cool | Cabbage, carrot, tomato, strawberry, onion, garlic, potato |
| All but snow | Banana, papaya |
| Any, under cover | Mushroom (no water) |

Long bean, morning glory, chili, eggplant, tomato, strawberry, banana and papaya
fruit again after picking.

- **Water:** crops only grow in wet soil. Craft a watering can, fill it at open
  water and right click the bed. Rain wets open beds, a channel beside a bed
  keeps it wet, and rice also drinks from water four blocks off. Beds drain
  overnight; a plant left dry for a day and a half dies.
- **Fertilizer:** right click an unfed bed with compost (from leaves, or left by
  spoiled food) to grow faster, or fish meal to grow faster and yield one more.

Out of season, crops wither. A **greenhouse** (glass overhead and a furnace
within four blocks) grows anything all year.

Fresh meat, corn and mushrooms go off overnight, fastest in summer and not at
all in winter. Smoke meat or bake potatoes in a furnace to keep them. Six cotton
make a warm coat, which helps while you carry it.

## Food, temperature and light

- Food runs down with time, faster when you sprint. Pigs, cows, fish and bears
  leave meat: hold it and keep the right button down to eat. Hungry players
  cannot sprint, and starving hurts.
- Snow and high peaks are cold, the desert is hot by day, nights are cooler,
  and rain or water makes you wet. Frost, heat haze or water drops show at the
  screen edge. Extreme cold or heat slowly hurts. A held torch warms you.
- A torch lights the way while held and stays where you place it, on the top of
  a block. Make more from coal ore and a stick.
- Items thrown into lava burn up.

## Sound

Sound effects are made by code when the game starts, so none need files:
footsteps, mining, breaking and placing, water, buckets, picking up items, eating,
animals, rain, wind, thunder and menu clicks. Thunder arrives after the flash.

### Your own sounds

Put a `sound-pack.txt` file in the project folder to replace any sound with
`.ogg` files of your own. It names a folder (a relative one starts from the
project folder), then one line for each sound:

```text
folder=C:/my sounds
stone=dig/stone*.ogg
step_stone=step/stone*.ogg
pig=pig1.ogg, pig2.ogg
```

The names are those of the files written by `--sounds` below; `step_` in
front means the footstep version. Sounds without a line keep the built-in one.
The file is not committed to git. Only share sounds you have the right to share.

### Music

Music comes only from your own `.ogg` files, listed in the same file. A piece
is picked to suit the time of day, with a quiet spell between pieces:

```text
music_menu=music/title.ogg
music_morning=music/morning*.ogg
music_day=music/day*.ogg
music_evening=music/evening*.ogg
music_night=music/night*.ogg
```

To listen to each sound outside the game, write them as WAV files:

```powershell
cargo run --release -- --sounds sounds-preview
```

## Not yet included

Village reputation and blueprints, tool wear, wall torches, and chat between players. Animals and dropped items are not
saved.

## Code

| Folder | Contents |
| --- | --- |
| `src/app/` | Window and game loop (`mod.rs`, `frame.rs`), controls (`input.rs`), opening and saving worlds (`worlds.rs`), playing together (`lan.rs`), command line (`cli.rs`), test pictures (`screenshot.rs`) |
| `src/audio/` | Sound generator (`synth.rs`) and mixer |
| `src/world/` | Blocks, chunks, terrain generation, chunk meshes, flowing water and lava |
| `src/game/` | The player session (`session/`), farming, seasons, commands, crafting, tutorial and achievements, inventory, health, movement, animals, dropped items, time and weather |
| `src/graphics/` | Renderer and shader, scene building, effects, model loading (`model.rs`), block textures |
| `src/net/` | Playing together: messages (`message.rs`, `wire.rs`), the host and the guest, finding games |
| `src/ui/` | Menus (`screens.rs`), HUD and slots (`hud.rs`), drawing basics (`canvas.rs`), pixel font |
| `src/storage/` | Saved worlds and settings |
| `src/noise.rs` | Random noise used everywhere |

Tests: `cargo test --release`

## Textures

Every block face is its own 16x16 PNG under `assets/textures/blocks`, and the
flowers and grass under `items`. The icons of everything else are taken from
its model or block faces when the game starts, so they always match. Paint over one and restart the game. A missing or
wrong-sized file falls back to the built-in picture. To write out any that are
missing, without overwriting yours:

```
cargo run --release -- --export-textures assets/textures
```

Water, lava and particles are still drawn by code.

## Models

Everything with a shape of its own is under `assets/models` as an OBJ file, an
MTL file and a PNG with its UV layout: tools and items (`items`), bows, muskets
and arrows (`weapons`), carts and boats (`vehicles`), the player, arms and worn diving gear
(`player`; the other three `body_` files are what guests on LAN wear), animals (`mobs`), and chests, torches, cactus and crops
(`blocks`). Edit them in Blender or Blockbench, or just paint the PNG, then
restart the game; nothing needs compiling.

- Keep the names of the objects (`o` lines): the game moves legs, wheels, oars,
  hammers and so on by name, and names starting with `glow` or `sway` light up
  or bend in the wind.
- Keep where each part sits: it turns about the same point as the built-in one.
- A file that is missing or cannot be read falls back to the built-in model.
- Pictures may be any size up to 2048 pixels, and all of them must fit together
  in one 2048 pixel wide sheet. Pixels less than half opaque are cut out.

To write out any that are missing, without overwriting yours:

```
cargo run --release -- --export-models assets/models
```
