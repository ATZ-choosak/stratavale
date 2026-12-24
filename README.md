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

- **Creative:** every block, never runs out, breaks instantly, flying, no damage.
  The catalogue is sorted into tabs: Blocks, Nature, Food, Gear and Parts.
- **Survival:** start with an empty bucket. Broken blocks drop on the ground;
  walk close to pick them up. Placing uses them up.
  Falling, drowning, lava and cactus hurt. Health comes back after a few
  seconds while you are fed.

You can switch mode from the pause menu.

## World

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
- Pigs, cows and deer live on grass, rabbits on grass and snow, fish in water,
  and bears on snow. A bear is calm until you hit it, then it bites back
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

## Spawn eggs

Creative has an **Eggs** tab with one egg for every animal. Right click with it
to hatch the animal where you point (a fish egg goes into water). Animals are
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

Hulls bob and lean on the water and leave a wake behind.

W and S drive, A and D steer, and Shift gets off. Shift and right click opens
the hold (27 slots on a cart, 18 on a boat). A long fall cracks a vehicle: right
click it with planks to mend it. Three left clicks pack up an empty, mended one.
Vehicles and their loads are saved with the world.

### Building your own

1. Put down a **build lift** (4 planks and 3 iron ingots at a workbench).
2. Build on top of it, keeping clear of the ground: any solid blocks, plus a
   **driver seat** (required), **engines**, **drive wheels** and **propellers**.
   All of them are in the Build tab in creative.
3. Stand so you face the way its front should be, and right click the lift. The
   structure comes loose as one machine (at most 256 blocks, 8 out from the
   lift).
4. Right click the machine to take the seat. To change it, right click an empty
   lift near it and it is set back down as blocks.

Wheels on the lowest layer roll it on land; a propeller under water drives it as
a boat. Both need an engine and coal to get anywhere. More engines go faster and
heavier builds slower. Wood floats and stone sinks, so build hulls of planks.
Machines turn as a whole: there are no hinges or moving joints, you cannot stand
on them while they move, and they take no damage.

(Shift and right click places a block against a lift instead of using it.)

Parts: an engine is 4 iron and 2 copper ingots at an anvil, a propeller 3 copper
ingots at an anvil, a drive wheel 4 planks and 1 iron ingot at a workbench, and a
driver seat 4 planks at a workbench.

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

Villages, beds, tool wear, multiplayer and wall
torches. Animals and dropped items are not
saved.

## Code

| Folder | Contents |
| --- | --- |
| `src/app/` | Window and game loop (`mod.rs`, `frame.rs`), controls (`input.rs`), opening and saving worlds (`worlds.rs`), command line (`cli.rs`), test pictures (`screenshot.rs`) |
| `src/audio/` | Sound generator (`synth.rs`) and mixer |
| `src/world/` | Blocks, chunks, terrain generation, chunk meshes, flowing water and lava |
| `src/game/` | The player session (`session/`), farming, seasons, commands, crafting, tutorial and achievements, inventory, health, movement, animals, dropped items, time and weather |
| `src/graphics/` | Renderer and shader, scene building, effects, model loading (`model.rs`), block textures |
| `src/ui/` | Menus (`screens.rs`), HUD and slots (`hud.rs`), drawing basics (`canvas.rs`), pixel font |
| `src/storage/` | Saved worlds and settings |
| `src/noise.rs` | Random noise used everywhere |

Tests: `cargo test --release`

## Textures

Every block face and item icon is its own 16x16 PNG under `assets/textures`
(`blocks` and `items`). Paint over one and restart the game. A missing or
wrong-sized file falls back to the built-in picture. To write out any that are
missing, without overwriting yours:

```
cargo run --release -- --export-textures assets/textures
```

Water, lava and particles are still drawn by code.

## Models

Everything with a shape of its own is under `assets/models` as an OBJ file, an
MTL file and a PNG with its UV layout: tools and items (`items`), bows, muskets
and arrows (`weapons`), carts and boats (`vehicles`), the player and arms
(`player`), animals (`mobs`), and chests, torches, cactus and crops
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
