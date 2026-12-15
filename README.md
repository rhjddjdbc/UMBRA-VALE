# UMBRA VALE: The Dying Lantern

A dark adventure in two parts for the terminal, drawn entirely with the upper
half block character `▀`. Every cell shows two pixels (foreground = top,
background = bottom), so a 100 x 28 cell screen is a 100 x 56 pixel picture,
lit in real time with soft shadows.

In Umbra Vale the sun has not risen for nine hundred nights. Beneath the
Hollow Spire, something called Ysh is waking. You carry the last lantern
that still burns amber.

There is no saving. Death is final: the vale forgets you and you begin again.

Play it in English, German, Russian or Spanish. Every sound and all the
music are synthesized while you play: the game ships no sound files.

**[Watch the full gameplay video, with sound (a little over a minute, MP4)](docs/gameplay.mp4)**
&nbsp; - &nbsp; **[Listen to every sound and all the music (15 minutes, MP3)](docs/sounds.mp3)**
([what is where](docs/sounds.txt))

| | |
|:---:|:---:|
| ![Title screen](docs/title.png) | ![Elder Maren in Umbra Village](docs/village.png) |
| The title: difficulty, cloak and language | Umbra Village, where Elder Maren waits by the well |
| ![A fight in Duskwood](docs/duskwood.png) | ![The lantern opens](docs/lantern.png) |
| Duskwood at night. The glowing floor is a heavy blow about to land | L opens the lantern: shades burn and recoil |
| ![Ysh, the waking god](docs/ysh.png) | ![The open world in the morning](docs/morning.png) |
| Ysh, the waking god, under the Hollow Spire | The morning: a new open world every time |
| ![The Windward Heath](docs/heath.png) | ![The Fen at night](docs/fen.png) |
| The Windward Heath, bent by a wind that never stops | The Fen at night: mist, bog pools, an old plank way |
| ![Lowfold rises out of its lake](docs/lowfold.png) | ![Nhal, who keeps the water](docs/nhal.png) |
| Lowfold, the drowned village, rises as its lake dies | Nhal, who keeps the water, at the bottom of the Wellspring |


## Run it

    cargo run --release

`cargo run` works too (the dev profile is built with optimizations).
You need Rust 1.85 or newer (the Rust of Debian 13), a terminal of at least
60 x 17 cells (100 x 28 is ideal), UTF-8, and a truecolor terminal for the
intended look. Play in a dark room, with headphones.

    cargo run --release -- --256        force 256 color output
    cargo run --release -- --truecolor  force 24 bit color
    cargo run --release -- --lang de    play in German (en, de, ru, es)
    cargo run --release -- --no-music   sound effects, no music
    cargo run --release -- --mute       no sound at all
    cargo run --release -- --volume 6   start at volume 6 (0 to 10, default 10)
    cargo run --release -- --help       all the options (a mistyped one is
                                        said, not passed over)
    cargo test                          plays the whole game headless in all
                                        four languages, every ending, and
                                        checks the fights, the translations,
                                        the sound, every screen at every
                                        size, and a hundred games of random
                                        keys
    cargo test long_random_play -- --ignored
                                        two thousand games of random keys
                                        (some minutes)
    cargo test --release bench -- --ignored --nocapture --test-threads 1
                                        how fast it is: each part of a
                                        frame, the bytes it sends, the
                                        sound (also sample by sample), and
                                        three hours in the open world

Dependencies: crossterm for the terminal, rodio for the sound card (without
its file decoders: there are no files to decode), libc to keep the sound
library's warnings off the screen. On Linux, rodio needs the ALSA headers to
build: `libasound2-dev` (Debian, Ubuntu), `alsa-lib-devel` (Fedora),
`alsa-lib` (Arch), `alsa-lib` and `pkg-config` (NixOS). Without them, or for
a game without any sound:

    cargo run --release --no-default-features

With no sound device (an SSH session, a container) the game says so once
and plays in silence.

The game waits while nobody can see it: when its window loses the focus
(in terminals that report it) or is too small to show the vale. **P**
pauses it by hand. A world that stands still is not drawn again until
something changes, so a paused game costs nothing.

How heavy it is: a frame takes about 1 to 2.5 ms on one core of a 2.1 GHz
server CPU (a frame comes every 33 ms), so while you play the picture takes
5 to 6 % of one core, and a paused game nothing. The sound, synthesized as
it plays, takes about 3 % more (5 % in a fight): even the busiest is made
about ten times faster than it plays. The game holds about 6.5 MB of
memory. While you walk, a frame sends 25 to 47 KB to the terminal in
truecolor, and about a third of that in 256 colors: over a slow connection
(SSH), `--256` is the lighter way to play. Each frame goes as one
synchronized update: a terminal that knows them shows the frame whole,
never half drawn; any other passes the marks over.


## Languages

![The same moment in English, German, Russian and Spanish](docs/languages.png)

The game speaks English, German (Deutsch), Russian (Русский) and Spanish
(Español). It starts in the language of your system (`LANG`, `LC_ALL`,
`LC_MESSAGES` or `LANGUAGE`) if it is one of these, otherwise in English.
On the title screen, **L** switches the language; `--lang en|de|ru|es`
chooses it from the command line.

Everything is translated: the dialogue and the lore, the item names, the
journal, the map, the HUD, the help, the epitaphs and the endings. The
translations were written for the tone of the game, not word by word: the
gravedigger's gallows humour, the old songs, the short sentences of the
narration. The German, Russian and Spanish texts get their articles and
cases right ("Du triffst den Wolf", "Ты бьёшь волка", "Golpeas al lobo"),
and the Russian and Spanish ones never guess whether the lantern-bearer is a
man or a woman.

How it works: English is written in the code. `lang/en.txt` numbers every
English text; `lang/de.txt`, `lang/ru.txt` and `lang/es.txt` translate each
number. A message made from a template (`The {} falls.`) is recognised when
it is shown; its pieces (names are texts too) are translated on their own
and set into the translated template, which can ask for a grammatical form
of a name (`{1:Nom} fällt.` with `@wolf|nom = der Wolf`). `cargo test`
plays through the whole game, every side quest and every scene in each
language and fails on any text without a translation, any missing form, or
any English left on a screen. `tools/extract.py` collects the English texts
from the sources and keeps the numbers stable.


## Sound

Everything you hear is computed while you play, from filters, noise and
sums of sine waves. Nothing was recorded, and the game ships no sound file.

**Effects.** About 130 sounds, each a small recipe of layers that are
mixed, filtered and given an envelope. They are built the way the real
things sound, not as beeps:

- *Things that ring* (a door knocked on, an anvil, a pane of glass, a
  clay urn, a bone, coins, the chapel bell) are sums of the partials of the
  material, each with its own decay; bells and bowls beat slowly because
  no bell is perfectly round.
- *Things that move against each other* (old hinges, rope, wood under
  load) creak by stick and slip: a bow dragged over a string, in effect.
- *Water* is a swarm of tiny bubbles, each one a sine that climbs as it
  dies, small ones higher and faster. *Fire* is crackle: short bursts at
  random moments, now and then a log that splits.
- *Bodies* are band-passed noise at the pitch of the thing that is hit:
  where a recording has its energy, the sound has it too, and a small sine
  below gives it weight.
- *Voices*, human, animal and the dead, are a buzzing throat pushed through
  the formant filters of a mouth. Every beast has its own growl, yelp and
  snap. What people say is typed out as you read it, the way a person
  types: the letters of a word in a quick run, a moment before the next
  word, a pause at a comma, a breath at the end of a sentence, and now and
  then a moment to think. Everyone types in a hand of their own (the elder
  weighs her words, a child types in fits and starts, the gods slowly) and
  on a machine of their own (lighter, heavier; a shade's muffled, a god's
  huge and ringing), and the keys are heard as they are typed: the letters
  (a quick run of them rattles together), the shift key before a capital,
  the space bar, a key struck harder after a pause. The story itself, and
  what stones and books say, is typed too, on a machine of its own.

Footsteps change with the ground (grass, stone, water, planks, bog, sand);
every weapon has its swing and every material its answer; a heavy blow
growls as it winds up, so you can hear it coming. Steps are the sound you
hear most, so they are kept soft and calm: the quietest sounds of the game,
and never more than five a second, however fast you run. Every sound is varied a
little each time it plays, so a hundred footsteps never sound like one
footstep a hundred times. What happens far from you is quieter, duller,
panned to where it happens, and sits deeper in the room's echo.

**Music.** Every place has a piece of its own, played by a small band of
synthesized instruments: a lute, an oud, a harp, a music box, a thumb piano,
a marimba, a handpan, a piano, glass and bells, a gong, a flute and a
whistle, strings, a choir, brass, a bowed bass and a set of drums (27 in
all, each one a recipe of partials, plucks, breath or skin). A piece is a
score: a tempo and a meter, a scale, and a few parts that each loop with a
length of their own, so the whole takes long to come round; no note is
played twice the same, and now and then a part leaves one out, as a hand
would. The pieces:

| place | the piece |
|---|---|
| title | the lullaby on a music box, D minor, with strings under it |
| village | a lute in six-eight (D dorian); a flute joins and quotes the lullaby, then strings and a hand drum |
| Duskwood | Phrygian: a flute, a hand drum, a bowed bass, plucked strings |
| Barrow, Nave, Mine | Locrian and slow: a bell, wood, a bowed bass |
| a fight against shades, the hollowed, wolves: anywhere | D minor, 132 beats a minute: two hand drums and a shaker, staccato strings on the tonic, brass, and after a few bars an oud over the top; the music of the place steps back |
| the Barrow King | a funeral march in G with the raised seventh: a drum, a tolling bell, brass, a choir of the dead, and bones that click |
| the Mother of the Mere | a waltz under the water: plucked bass, a harp, a drowned bell, women's voices on a scale with one note too sharp |
| the Burrower | seven eighths, two and two and three: pick strokes on stone, a bowed grind a semitone wide, brass, an oud that climbs out; half and whole steps in turn |
| Hollow Spire | tritones sung ooh, glass, a gong |
| Ysh | 144 beats a minute, double harmonic scale: a galloping taiko, short strings that snarl, low brass, and a choir that comes in once the fight is on |
| morning | a harp and a thumb piano in a pentatonic scale, a whistle |
| Windward Heath | three beats, minor pentatonic: a bowed bass, a whistle, a drum |
| Fen | three against two: plucked bass, marimba, wood, a tom |
| night | a handpan, strings, a flute |
| drought | Hungarian scale: an oud, a goblet drum, a flute; sparse, with the cicadas loud |
| Wellspring | whole tone: glass, a choir singing ooh, bells |
| Nhal | whole tone in a rolling six-eight: toms, harp ripples, glass tritones |
| death | a bell and strings stepping down |
| dawn | the lullaby in D major: a music box, a harp, strings, a choir |
| rain | a piano in Lydian, strings |

Under the band lie the sounds of the place itself: wind on the heath, leaves
in the gusts, drips in the Barrow, frogs in the fen, crickets, an owl and a
far wolf at night, cicadas in the drought, something old creaking in the
Spire, rain after the end. Water and fire follow you, not the mood: a lake
or a campfire close by is heard whatever place you are in. Only the title
and the dawn share a melody, the lullaby, in minor and at the very end in
major; the village flute plays its first four notes.

**When the music changes.** The pieces cross-fade: the old one goes out as
the new one comes in, over a few seconds when you walk from one place to the
next, over half a second when a fight begins (the music of a fight must not
wait), and over nine seconds when the world dries out, so that the
drought creeps in. A fight is on while something that hunts you is within
seven steps (a moth at the lantern is no fight, a boar that you have left
alone is none); the music stays a few seconds after the last blow, then the
place has its own again. Ysh and Nhal, and each of the three guardians,
keep their own pieces however many shades are about.

**How it plays.** The game only queues sounds and names a mood; the main
loop hands them to the audio thread over a channel and goes on drawing.
The engine is a single endless stereo `rodio` source: rodio pulls samples
on its own thread, the engine picks up commands between samples (never
waiting) and mixes music and effects through one shared stone room (a
reverb) that grows or shrinks with the place. The same engine renders
offline: the gameplay video's soundtrack and the sound gallery are made by
feeding it the same commands at the same moments (`--record`,
`--sound-gallery`); in the video each shot gets the piece of its place, cut
in at a bar where the whole band is already playing, as a film would (no
shot is shorter than four seconds, and a piece plays on across two shots of
the same place), and the fights have the fight theme.

**How it was tuned.** By measuring, not by ear alone: the spectrum, the
decay and the rhythm of each sound were compared with real recordings of
the same kind (the ESC-50 collection: footsteps, doors, fire, rain, water,
bells, glass, birds, dogs, cats and so on; it is not part of this
repository). `tests.rs` checks that every sound is audible, never clips,
ends, and that the engine keeps up with real time while it mixes a fight
over the busiest music. The pieces were checked against each other the same
way (`tools/musiccheck.py`: loudness, the colour of the sound, notes a
second, the pulse): none of the twenty is a close neighbour of another,
except the title and the dawn, which share the lullaby. That is a
measurement, not a listening test.

## Difficulty

Chosen on the title screen with **A / D**. **W / S** picks the color of
your cloak (dusk violet, ash blue, wine, ember, indigo, deep teal or pilgrim
bone); the little figure under the lantern wears it.

    EASY     14 vigor, a slow flame, fewer and weaker enemies
    MEDIUM   10 vigor, the vale as it was meant to be
    HARD      8 vigor, a hungry flame, more enemies, sharper teeth
    INSANE    6 vigor, a greedy flame, everything hunts you

Difficulty changes vigor, how fast the lantern burns, how many enemies there
are, their health, speed and damage, how far they notice you, how much
herbs heal, what shrines restore, the gods' health, and hunger and thirst.
On every difficulty, death is permanent.


## Controls

    W A S D / arrows   move; walk into people, shrines, enemies and water
                       to talk, pray, strike or drink
    E / Enter          use what is in front of you (fish at water), next page
    Space              dodge: a quick step back, a moment untouchable
    Shift + arrow      dodge that way
    L                  open the lantern: a burst of light (costs oil);
                       on the title screen: switch the language
    X                  switch weapons
    I                  your pack (W/S choose, E use; weapons are taken up,
                       two feathers become three arrows)
    J                  journal: task, side quests, secrets, statistics
    M                  map of what you have explored
    H                  chew a bitterroot
    G                  eat (open world)
    T                  drink from the waterskin (open world)
    F                  loose an arrow the way you face (needs the bow)
    B                  build a campfire in front of you (needs a tinderbox)
    C                  switch truecolor / 256 colors
    V                  sound: music and effects, effects only, off
    , / .  (or < / >)  volume down / up: 0 to 10, 3 dB a step
    + / -              brightness
    ?                  help
    P                  pause
    Esc                skip a conversation
    Q                  quit; in the middle of a journey it asks once
                       (nothing is saved): Q again to leave
    Ctrl+C             quit at once

The journal and the help have pages where the screen is small: E (or the
arrows) turns them. The letter keys work on a Russian keyboard layout too:
they are where they are on a Latin one.


## Part one: the dying lantern

Fuel burns away and the light shrinks with it. Shrines refill it; cold
shrines need Lantern Oil first. The lower the flame, the bolder the shades;
with an empty lantern the dark itself bites.

To open the Hollow Spire you need three Flame Shards, held by three
guardians: the Barrow King under the cemetery, the Mother of the Mere in the
Drowned Nave, and the Burrower in the Starfall Mine. Behind the gate waits
Ysh. The story world is hand placed on a fixed seed, the same on every run.

Eleven side quests (the journal tracks them): the Silver Locket, the Long
Way Round, Every Name, Six Nightcaps, Iron from the Sky, the Antlered Man,
Payment for the Ferryman (Charon), the Pilgrim's Pages, the Drowned Bell,
Maren's Starglass and the Mere's Pearl. They give a moth charm, a stronger
heart, a shovel to dig with, a pick, three weapons, a bow and arrows, a
flask for the lantern, a compass, relit shrines and map markers.

![The journal](docs/journal.png)


## Fighting

Walk into a foe to strike it. What you hold matters, and the best blades
are not on the main road: three of the four weapons are side quest rewards,
and each is stronger than the Grave-Iron Blade, with a nature of its own.

    Grave-Iron Blade   Tobin's coffin-nail blade, on the main road. Steady,
                       bites shadows fully.
    Silver Knife       Wren's mother's knife (the Long Way Round). Very
                       fast; silver tears the restless dead (wights,
                       the hollowed, the drowned, husks). Weak on shadows.
    Charon's Oar       paid the ferryman? He gives you his old oar. Heavy,
                       sweeps three tiles at once and throws foes back,
                       even big ones. Weak on shadows.
    Starforged Blade   Garrick's star iron (Iron from the Sky). The hardest
                       blow; every strike stuns and stops a heavy blow
                       being wound up, and burns a little oil.

New weapons are taken up when they are better; X switches between all you
carry. Arrows (F) hit anything in a line; two feathers fletch three more.

Space dodges: a quick step back, two tiles, untouchable for a moment, then
you need a breath. Shift + arrow dodges sideways or forward.

Big things telegraph: before the Antlered Man, a boar, a bear, the hollowed,
husks or the Barrow King land a heavy blow, the floor glows like embers
where it will fall. A charge runs in a line (step aside), a sweep covers
you and both sides (step back). Ordinary blows do not stop a bear; star
iron and light do. Wolves come at you from the sides as a pack and keep
away from fire. Shades crawl in a bright light and race in the dark. Ash
moths flutter in Duskwood and the hills, drawn to a bright flame; they do
not bite, they eat the light, unless you wear the moth charm.

L opens the lantern: light floods out for a moment. Shades within reach
burn, recoil and freeze; ash moths burn up; everything close is blinded
and its wound-up blow is broken. It costs 8 oil and needs a few seconds to
gather again.

The gods fight in phases. Ysh's eye only opens while every brazier burns,
and it keeps swallowing them; at half strength it tears its shadow loose,
three times over, and the eye stays shut until you unmake them, which only
light can do (beside a burning brazier, the pale fire lends your lantern
its light for free). Nhal lies deep while its four urns hold the rivers;
break them and it must rise to breathe. Wound it four times and it dives
early; at half strength it pulls two rivers back into their urns.

Twenty-two secrets are hidden in both parts.


## The morning, and the drought

After Ysh the sun rises on a new open world, generated from a new random
seed every time: island, mountains, forests, rivers, lakes, ruins, camps,
deer, rabbits, foxes, boars, wolves, bears and birds. Hunt with the bow,
gather berries and mushrooms, fish, cook at campfires, eat and drink. Five
sunstones wait for the Dawn Temple.

Every island has two sides with weather of their own, on a random axis:

    The Windward       heather, rust bracken and gorse, flattened by a wind
    Heath              that never stops; boulders, cairns and hawthorns
                       bent so long they lean even in still air. Clear air,
                       dust on the wind.
    The Fen            black peat, bog pools, reeds, drowned trees standing
                       dead. Mist by day, will-o'-wisps at night. The bog
                       holds on to your boots (you walk slower); an old
                       plank way runs through the middle. In the drought
                       the fen cracks into black plates, the mist burns off
                       and what the peat kept comes to light.

The land is random, but some places in it are written by hand and only
put down by the seed where they fit:

    Lowfold            a drowned village under its own lake. On still
                       nights a bell rings under the water.
    Edrik's camp       a woodcutter's clearing; his diary lies on the
                       chopping stump (Bram's brother, from part one)
    The chapel of      empty by day. After dark, small lights sit in the
    small lights       pews and wait for a hymn.
    The ring of the    standing stones that wake at first light, and show
    first morning      you where the water is going
    The fallen         climb what is left of the stair and the land below
    watchtower         goes on your map
    A room in the      a crack in a mountainside, a short passage, a table
    rock               set for two. Not meant for you.
    The deer meadow    a herd, and a pale fawn
    The old steps      on the shore of the lake that will drain last

Places you find are named once and marked on the map (M).

The first days are green. Then the water starts to leave, and the drought
tells a story rather than just fading the colors. Lowfold's lake dies
first: within the first day of the drought the village stands up out of
the mud, roofless houses, a chapel, a churchyard, a well ringed with fish
bones, a ledger that explains why it drowned. Then the rivers go, the lakes
shrink from the shore inward, grass turns to straw, flowers wilt, bushes
and leafy trees die. Fish crowd into the shrinking water, get sick, and end
up on the cracked mud.

The animals tell it too. At first there are many; then few, thin, and the
wolves stop waiting for night; then carcasses; at the end almost nothing,
except around one pool: the last green, which stays alive to the very end
and where every animal left in the world gathers, too tired to run from
you. The pale fawn walks that whole road: from the meadow to the puddle by
Lowfold's well to the last green, where it lies down. Whether it gets up
again is up to you, and the end remembers.

About 35 minutes of play after the morning, the last lake drains.


## Part two: the thirst

Nhal, who keeps the water, is as old as Ysh. While Ysh kept the vale dark,
Nhal slept; the sun you brought back woke it, and it called every river
home. The first part already hints at it, if you listen.

Go down the wellspring where the last lake drained. Break the four urns
that hold the rivers; then Nhal has to rise to breathe, like a fish on a dry
bank, and you can strike. At half strength it pulls two rivers back.

Only if you finished the side quest of the Mere's Pearl do you get a choice
at the very end. Either way, the water comes home, and the game ends: there
is no open world afterwards.


## How long it takes

The shortest possible walk through the main story is about 1000 steps
(`cargo test -- --nocapture main_route_length`), two minutes of pure
walking if you already know every path. Real play adds the dark, fights,
four dungeons to explore, shrines and dialogue; a first run of part one
takes somewhere between 40 and 90 minutes, more with the side quests. The
drought always takes about 35 minutes of play, and the Wellspring and Nhal
come after that.


## Code

    src/main.rs      terminal setup and restore, main loop, options
    src/engine.rs    pixel engine: Rgb/Rgba, Layer (ellipse, blob, ball,
                     glow, line, compositing), GBuffer, noise, seeded RNG
    src/term.rs      half block output, diff based redraw (each cell written
                     with the glyph that needs the fewest color changes,
                     each frame as one synchronized update), truecolor and
                     256 color (dithered) encoding, the letters it may write
    src/lang.rs      the four languages: catalogs, templates, forms
    src/world.rs     tiles, maps, light transmittance (the shadow rays, a
                     tile looked at once per ray), the story world
    src/dungeon.rs   rooms and corridors for the Barrow, the Nave, the Mine,
                     the Spire and the Wellspring
    src/wild.rs      the random open world, its drought plan, day and night
    src/sites.rs     the handmade places put into it
    src/entities.rs  player, people, creatures, items, particles
    src/quest.rs     items, stages, flags, side quests, secrets, dialogue
    src/sprites.rs   pixel art sprites, palettes, cloaks, 5x7 font
    src/game.rs      state, difficulty, dialogue, death, endings, camera
    src/typist.rs    how a conversation is typed: the rhythm of the keys,
                     everyone in a hand of their own
    src/hear.rs      what things sound like: the ground, weapons, beasts,
                     and who types how
    src/interact.rs  movement and everything you can walk into
    src/ai.rs        creatures, guardians, Ysh, Nhal, arrows, blows
    src/survival.rs  hunger, thirst, the drought, wildlife, part two
    src/render.rs    deferred lighting with per pixel shadows, daylight,
                     memory fog, post effects
    src/tiles.rs     ground, walls, objects, the Spire, Ysh and Nhal
    src/ui.rs        panels, HUD, title, journal, map, endings, portraits
    src/input.rs     key mapping (also for a Russian keyboard layout)
    src/audio/       the sound: synth.rs (oscillators, envelopes, filters,
                     reverb, voices), sfx.rs (every sound effect),
                     band.rs (the instruments and the score of every
                     piece), music.rs (the moods: the weather of each
                     place, and the band), mod.rs (the mixer, the
                     player, offline rendering)
    src/demo.rs      the scripted tour for the gameplay video, and its
                     soundtrack
    src/num.rs       rounding (floor, ceil, trunc, fract) without a call
                     into the maths library, the same bit for bit
    src/tests.rs     playthroughs, reachability, open world seeds,
                     translations, every screen at every size
    src/fuzz.rs      random play: random keys in every scene, on screens
                     from 1 x 1 to 240 x 70; nothing may break
    src/bench.rs     how fast it is (see "Run it"), hours of play, and the
                     sound as the engine's own floats, to compare two
                     builds by (`UMBRA_SOUND_BITS=file cargo test --release
                     sound_bits -- --ignored`)
    lang/            en.txt (the numbered English texts), de.txt, ru.txt,
                     es.txt
    tools/           extract.py (collect the English texts), video.py
                     (screen dumps to PNG, MP4 with sound, and GIF),
                     sounds.py (the sound gallery as an MP3 with chapters),
                     soundcheck.py (where a sound has its energy and how it
                     decays, to compare it with real recordings),
                     soundtrack.sh and soundtrack.py (the music as one MP3
                     per piece), musiccheck.py (how much the pieces differ
                     from one another, by measurement),
                     docs.sh (makes everything in docs/)

Developer tools: `--snapshot <scene> <file> [cols rows]` renders one scene
into a text dump of the cell grid, `--record <dir> [cols rows]` plays the
gameplay tour into one dump per frame and its soundtrack into `audio.wav`,
`--sound-gallery <file.wav>` writes every sound effect and every mood of the
music one after another, then two examples of the music changing (a fight
breaks out in the village; the world dries out), and prints where each one
starts,
`--sound-files <dir>` writes each sound as a WAV file of its own,
`--soundtrack <dir> [seconds]` writes every piece of music as a WAV file
(`sh tools/soundtrack.sh` makes them into MP3s).
`sh tools/docs.sh` turns them into the pictures, the video and the MP3 in
`docs/` (needs Python 3 with Pillow and numpy, and ffmpeg).

This game is licensed under the GPL v3.
