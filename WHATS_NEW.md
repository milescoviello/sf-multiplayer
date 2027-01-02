# What's new

Newest first, a few lines per change. How a change was made and measured is in its pull request. Entries from before the
Rust server are shortened; the full text is in the [history of this file](https://github.com/milescoviello/sf-multiplayer/commits/main/WHATS_NEW.md).

## 2027-01-02: sparks, blood, bullets and lasers look right

- Sparks, blood and smoke have the colors of the game in every step of their life, bounce off walls and floors like there, and start where the
  bullet, the saw or the laser hit.
- The glow where a laser gun burns follows its beam one frame behind, as in the game, and the lasers of a map do the same.
- The golden sword leaves as many sparkles as it should. When someone picked it up, it threw a whole cloud at once.
- A punch sprays in the direction in which it began, and the trail of a thrown sword reaches to the point where it sticks.
- Names and other texts stand before or behind sparks as in the game.
- A black hole sucks in sparks from its first moment, the grass on the maps throws leaves when somebody falls into it, and the small balls of
  the last boss gun circle around the big one.
- Lasers on a map that still slides in end where they hit something.
- Snow falls as thick as in the game. On some winter maps up to one flake in five was missing.

## 2027-01-02: maps from the Steam workshop on a server

- A server that names a folder with workshop maps (`workshop` in its settings) plays them in its lobbies, as a host does in the game.
  The game downloads what a player doesn't have. The client without Unity takes them from the folder where Steam keeps them.

## 2027-01-02: a boss gun that was thrown away is an ordinary gun

- As in the game, a boss gun that lies on the ground is the gun it looks like. Whoever picked one up got the boss gun back.
- Whole matches with more and less health, with regeneration and with other weapon drops are the game's in every bit.

## 2027-01-02: bots stop shooting at somebody who blocks

- Every fortieth fight between two bots ended with one killed by its own shots, which the other had blocked. A bot whose shots came back
  more often than they hit now waits until the other cannot block, and throws its gun from close by, the M16 as well. Against
  somebody who does not block it fires as before.

## 2027-01-02: bots cross maps full of spikes again

- The rule that keeps bots out of lasers also kept them from every spike, and on one map both stood on their ledges until the time was
  up in half of the fights. It is now for lasers and for what moves.

## 2027-01-02: a bad line hides no death

- Between the client without Unity and the server, deaths, pickups, drops, chat and map changes arrive once and in the order they
  were sent, also when the line loses packets, as through Steam. In half of the matches on a bad line a player missed a death that
  the other one saw.

## 2027-01-02: bots break the ice when it keeps them apart

- Since bots no longer shot at ice, two of them could stand on both sides of it for good: every fourth fight on one map. Now one with a
  gun shoots at it when nobody was hurt for seven seconds.

## 2027-01-02: bots no longer run into lasers

- Whatever a bot is up to, it does not run where a laser or another danger is about to hit it, as long as another way is safe. On the
  maps with lasers it dies about half as often without an enemy.

## 2027-01-02: bots keep out of lasers that pause

- On one map the lasers go off for a second and come back. Bots ran through and burnt in every third fight there. They keep away from
  them now and win 97 instead of 62 % on that map.

## 2027-01-02: nearly every recorded fight is the game's to the last digit

- 21 of the 23 recorded fights with weapons on the maps of all ten worlds are the same in every bit. The other two differ only
  in numbers so small that the game turns them into zero.
- Who dies by the blast of a rocket dies by suicide, whoever fired it. The shooter got a kill, also for their own death.
- A rocket that has blown up is gone before guns that lie around look at what is below them.
- A shot draws its spread and its sound after everything else of the frame has moved, and the camera shakes in the order of the
  game.

## 2027-01-02: weapons, snakes and the text of the join room look right

- A bow on the ground keeps its string, and the spikes of the Halloween saw move.
- Snakes and bows stay in one piece while they shrink at the end of a round. The body of a snake slid away from its head.
- The copies a player leaves when it blinks fade from the first frame on, and their heads shrink when the round ends.
- Trails of shots are no longer covered by the hand that fired them, and an arm does not jump ahead for a frame when the
  hand goes to a weapon.
- When the first map comes, the text "press every button to join" shoots off to the side. It vanished at once before.

## 2027-01-02: mouse and keyboard in the menus of the level editor

- In the level editor of the client without Unity a click puts the caret into the name of the level, a drag selects, also
  beyond the edges of the field, and a double click selects a word. The arrow keys and WASD go from button to button, and
  Enter presses one.

## 2027-01-02: try out a level in the level editor

- PLAY in the level editor of the client without Unity works: a fighter falls into the level and runs,
  jumps, punches and pushes things as in the game. Escape goes back to building, and so does a death after two seconds.

## 2027-01-02: bots waste fewer bullets

- A bot fires only when nothing stands where its barrel points, and not just when it sees the enemy. 27 instead of 20 % of its shots
  hit, with a fifth fewer bullets.

## 2027-01-02: more fights the same to the last digit

- 19 of the 23 recorded fights with weapons on the maps of all ten worlds are the same in every bit, among them every fight on
  the Winter and Factory maps.
- The second part of a laser shrinks in the hand when a round ends and is gone afterwards, so a laser gets lighter.
- What a map leads and then lets go flies on with the speed it had.
- Pieces of a map that hang on a mirrored piece hang right. They were thrown out of the map on one level.
- A gun that hits several parts of a player at once shakes the camera in the order of the game, and a gun held against a wall
  after the map has come in lies there the same.
- A player who blinks is turned the same to the last digit afterwards, and the crates of the next map meet in the order of the
  game.

## 2027-01-02: bots no longer shoot at ice and crates

- A bullet that breaks a piece of ice or a crate stops there. Bots fired every sixth one at somebody behind such a piece.
  Without that they lose about a quarter to a half fewer fights with a gun on those maps.

## 2027-01-02: bots no longer punch into a punch

- Whoever punched in the last 0.3 seconds cannot be hurt by a later punch. Bots threw every eighth punch into that. Now they wait the
  tenth of a second it takes, and hit.

## 2027-01-01: play the levels you built

- Levels saved in the level editor of the client without Unity are in its menu among the maps, under CUSTOMLOCAL, and a
  local match goes over them like over any other map. A recorded match on two saved levels is the same as in the game in
  every frame.
- The list of maps shows the picture that was saved with the level, and a lock for a level without one.
- The mouse wheel works in the level editor: it changes the size of the level and scrolls the list of levels.

## 2027-01-01: bots judge better where their plans end

- A bot has two networks now: one chooses what to do, the other only says who is ahead. Thinking ahead asks it from both sides, its
  own and the enemy's, and trusts the mean. Trainings and bots from before cannot be loaded any more.

## 2027-01-01: bots turn back shots with a rested block

- A block gets narrower each time it is pressed. In sight of a gun bots pressed it without a pause, and most shots went past it. Now
  they wait for the shot and block in the frame after it. With bare hands they lose a third less health to a marksman.

## 2027-01-01: fights on every map, compared with the game

- Two players with random weapons fought on each of the 120 maps in the game, and the same fights were played here. Most of
  them are the same in every bit, and what the others showed is fixed step by step.
- A shot fired while the next map slides in hits the player who just died. It flew through before.
- A chain or a crate that breaks holds until the end of that frame, and a broken chain link no longer hangs in the air when
  the map leaves.
- Who leans on a pillar of lava slides as in the game while the lava under it grows.
- The camera shakes the same to the last digit when a weapon and the crate it hits both shake it.
- Weapons that are left when a map ends vanish in the order of the game, so the crates of the next map fall the same way.
- A windmill keeps its turn to the last digit while its map slides away.

## 2027-01-01: the level editor opens in the client

- EDITOR in the menu of the client without Unity opens the game's level editor: place, move, turn and delete things
  and weapons, choose a theme, save, load and delete levels, with its sounds. It saves the same files as the game, and
  the two open each other's levels. In recorded visits every picture of the tools, themes, dialogs and lists is the same
  as in the game. PLAY does not try the level out yet (issue 910).

## 2027-01-01: bots whose blocks hold, and whose punches go around yours

- The game compares a block with the direction the attacker aims in when the fist arrives, not with where they stand. Bots now turn
  their block with it in every frame. They turn back twice as many punches, and the thinking bot wins 192 of 240 fights
  against itself without it.
- While its punch is on the way, a bot swings its aim from one side of your block to the other. The fist still comes straight, but
  no block counts.

## 2027-01-01: maps from the level editor look like in the game

- In the client without Unity, a map from the level editor or the workshop has the background of its theme, the strip of
  ground on its blocks and their material. Plants on the blocks stay hidden, as in the game, which never shows them.

## 2027-01-01: the fan keeps turning

- In the client without Unity, the blades of a dropped fan keep turning on the ground, as in the game.

## 2027-01-01: barrels fly as in the game while a map leaves

- A barrel that is hit by the map that leaves went another way on one of the western maps. All but five of the 166 recorded
  matches now play the same here in every bit, and those five differ only in numbers too small to see (issue 814).

## 2027-01-01: every weapon flies as in the game, to the last bit

- A map that leaves takes its walls along before the shots fly, as in the game. A shot that grazed such a wall stopped a
  little too early.
- In slow motion the golden sword keeps its inner part where the game has it, and stuck in somebody it shakes the camera at
  the right moment.
- A weapon that is still on its way into a hand when the round ends, a barrel that burns while the map changes, and ice that
  has just arrived lie where they lie in the game.
- All weapons were recorded in the game in 25 matches. Every one of these matches plays the same here, bit for bit.

## 2027-01-01: the ball and chain holds who it hits

- The ball of the ball launcher chains the first player it hits to itself, as in the game. It only bumped into players.
- The last shot of a gun exists before the empty gun falls, and somebody who carries a gun to the next map keeps the things
  around in the game's order. Snakes, glue and balls then move bit for bit as in the game.
- The needle gun plays its first sound, and what the glue lets go of flies on from where it was torn off.
- When a round ends in slow motion, snakes and balls shrink from where they are seen. They jumped ahead a little.

## 2027-01-01: bots throw so that it hurts

- The more frames a second, the more often a thrown weapon flies through somebody and does nothing, as in the original: at 60 most
  throws count, at 360 about one in seven. Bots now let go at the right moment at every frame rate, also from very near, and get
  out of the way of what is thrown at them.

## 2027-01-01: parts of a map lie as in the game

- In the client without Unity, parts of a map that lie at the same depth cover each other as in the game also in a match of
  its own, not only in the compared recordings.

## 2027-01-01: snow melts

- In the client without Unity, the snow on the winter and christmas maps melts on the ground from the first moment on, as in
  the game. Up to a third too many flakes were in the air when a map came in. These maps are also drawn faster.

## 2027-01-01: bots expect people to be people

- When a bot thinks ahead, it expected a player to run and punch like a bot. Now half of what it thinks through has the player go
  on with what they are doing. In recorded fights that was more than twice as close to where people really went.

## 2027-01-01: maps with many chains arrive smoothly

- The maps with many hanging platforms no longer stop the picture for a moment when they slide in. The worst frame of Lava9 is
  three times as fast.
- The client without Unity also draws these maps faster while they are played: Lava7 with 1.6 times as many pictures a
  second.

## 2027-01-01: bots keep the good guns

- Bots no longer throw an M16 at whoever comes close, and an AK, a beam or a pumpkin gun only from very near. They win more with
  these in the hand. Most other guns still hit harder thrown.

## 2027-01-01: bots know who can hit

- Whoever's punch is blocked can neither punch nor block for a second and a half. Bots now come for them at once, and run when it
  happens to them. They used to walk off to a weapon or stand there.
- They no longer punch right after somebody else did, which only throws them back.

## 2027-01-01: bots get out of the way

- Bots see where a sweeping laser or a pusher will be and step back, go on or jump before it gets there. They ran into them.

## 2027-01-01: the picture of a map in the menu

- In the client without Unity, the map page shows the picture of the map under the cursor beside its name, as in the game.

## 2027-01-01: everything moves in the game's order

- Shots, black holes, moving maps and weapons act in the order in which they came into the game. A shot that just passes a map
  on its way in hits where it hits in the game, and the camera shakes the same.
- A weapon that somebody gets on the way to the next map goes through what lies around, and the shell of the saw too. They
  pushed guns away.
- The pellets of a shotgun that hit late stay silent when the first one is gone already, as in the game.
- Spikes that leave the floor of a factory in the same step go in the game's order, so that map plays bit for bit like the
  game.

## 2027-01-01: heads against swinging platforms

- Somebody who flies against a platform or a crate without quite touching it bounces off as in the game. In some of these
  moments the game moves only the one who flies and not what is hit, and now the server does too.

## 2027-01-01: bots punch and shoot without a pause

- Bots begin every punch and every shot as soon as the game allows it. They waited up to a thirtieth of a second each time.

## 2027-01-01: guns that wait for the next round

- A gun that lies still on two platforms when a round ends moves on exactly as in the game. It lagged behind by one step.
- When several things hit each other in the same step, each hears of it in the game's order. That also decides which random
  sound or shake comes next.

## 2027-01-01: the pages for weapons and maps

- In the client without Unity, the map page lists every map under its world, eight on a page, and the arrows or the bumpers of
  a controller turn the pages. The page was empty and named the worlds wrongly.
- Weapons, maps and whole rows can be switched on and off, and stay that way after the next start. A click did nothing.
- The pages of the menu are the same as in the game in every pixel.

## 2027-01-01: the picture behind the menu

- In the client without Unity, the picture behind the open menu is blurred as in the game. It was sharp and only darker.

## 2027-01-01: bots jump twice as high

- Bots know the highest jump of the game: aim straight up, then jump, punch and block in the same moment. It goes more than twice
  as high as a plain jump, and players can do it too. It wins 145 of 240 fights against the same bot without it.
- With a sword, a spear, a whip or a laser sword in the hand they swing to get around: each swing carries the whole body.

## 2027-01-01: bots think in time on every map

- In `--bots` matches the thinking bots also keep up on maps with hundreds of loose things, such as the ones with hanging
  platforms. There they answered too late for seconds at a time and fought without thinking ahead.
- The frames in which such a map slides in are up to three times as fast.

## 2027-01-01: signs and names to the last pixel

- In the client without Unity, the letters of signs, names and counters stand exactly where the game has them, also while the
  picture shakes.

## 2027-01-01: nobody stands behind the railing

- In the client without Unity, parts of a map that move are drawn behind or in front of the fighters as in the game. A house
  that had been pushed a little covered the fighter on its roof.

## 2027-01-01: the count down of the pumpkin

- In the client without Unity, the four maps with a pumpkin boss show their 3, 2, 1 in the middle of the picture when it comes.

## 2027-01-01: barrels, piles and explosions as in the game

- Barrels that are thrown into a map wobble as fast as in the game. They had the speed of another barrel.
- A pile of crates that is woken moves the way it does in the game, and things that land on a hanging platform push it in the
  game's order.
- A barrel explodes after everything else of that frame has moved, so weapons that float above it fly as far as in the game.

## 2027-01-01: shields, bars and the name of a boss's phase

- In the client without Unity, shields, bars and the pictures in the menus are cut exactly where the game cuts them, and the
  name of a boss's phase and the bob of a chat bubble no longer lag a frame behind.

## 2027-01-01: who goes through the door

- The fading picture that a player leaves behind at the door of the online room, and the boss when it blinks, stands where the
  game has it. In the client without Unity it was a step ahead.

## 2027-01-01: what stays when the map changes

- The ring of the ring gun, grenades and explosions go on when a round ends, as in the game: only what the game marks goes with
  the map. Everything a gun had made shrank away.

## 2027-01-01: bots that know the rules of the match

- A bot in the window knows how much health everybody has, how often weapons fall and which ones are off. It thought that every
  match has the usual rules.
- It thinks ahead at the frame rate of the window also above 240 frames a second.
- Bots train against somebody who lets the others fight and comes for the one that is left.

## 2027-01-01: trails as long as in the game

- In the client without Unity the trail behind a bullet has the length and the thickness of the game's. It was too thin, and
  after a hit it was gone too late, most of all in slow motion.

## 2027-01-01: waits that end in the right frame

- In the client without Unity the error text of the loading screen comes in the same frame as in the game, also after the
  game has run for a while. The same goes for the pause menu and the names above the players.

## 2027-01-01: bots that foresee the game as it runs

- A bot that thinks ahead plays its futures at the frame rate of the game, up to 240 frames a second, and not at 120. It won 77 of
  120 fights against the same bot with the coarser ones. It needs half the time for it.

## 2027-01-01: golden swords, rockets and spikes

- In the client without Unity the golden sword appears behind the one it hits, waits and dashes in with a line of sparks, as in
  the game. It stuck in its target at once, and a ring kept pulsing where it had hit.
- The sticky rocket shrinks when the map changes, and the needles of the spike gun have their full length.

## 2027-01-01: what shrinks gets lighter to turn

- When a map leaves and its things shrink, they spin as fast as in the game when something hits them. Before, they kept
  turning as if they still had their full size.

## 2027-01-01: bots that see what their moves lead to

- A bot in the window judged each of its moves by a single frame of it. Now it sees the whole move, and plays almost as well as
  one that has no delay at all.
- It reads what others do from the way they run and where they aim. Before, somebody who flew from a punch seemed to run.

## 2027-01-01: things lie and hang on maps as in the game

- Weapons, crates and fighters on chains, wheels and hanging platforms end up exactly where the game puts them, also
  while the map leaves. 14 recorded fights on such maps went another way after a few seconds.
- What lies still and is hit or pushed wakes in the order of the game, so piles fall the same way.
- On the Halloween maps the countdown and the laugh come in the frame in which the game has them.

## 2027-01-01: the ice pulses

- In the client without Unity the background of the ice and Christmas maps pulses a little, twice a second, as in the game. It
  stood still before.

## 2027-01-01: sparks that were missing

- In the client without Unity the streaks that fly from a hit are seen for every weapon. They were missing for the lasers, the
  lava guns, the spikes, the two strongest pistols and nearly all Halloween weapons.
- The flash and the sparks of the Halloween weapons are as large and fly as far as in the game. They had half the size.

## 2027-01-01: the fan blows

- In the client without Unity the wind of the fan is seen: white streaks, as in the game.

## 2027-01-01: bots that stop before a laser

- A bot no longer runs into a laser that stands between it and its enemy.
- Bots train more on the maps on which they lose.

## 2027-01-01: maps look right while they are played

- In the client without Unity the trees and the moon on the Halloween maps move their eyes and mouths, as in the game.
- What a map starts is seen in the same frame as in the game, not one later: the flashing end of a laser, sparks and dust.
  The ends of lasers flashed against the beat of the game.
- Sparks of lasers, lamps and machines that hang on joints begin anew when a map has slid in, as in the game.
- Four laser maps no longer get dark when they leave: the game fades one of their backgrounds, the client faded all.

## 2026-12-31: bots that fly on their shotgun

- A bot with a gun that kicks uses it to move: a shot at the floor lifts it four times as high as a jump, one backward carries it
  twice as far as a run. It falls into fewer pits that way.
- It throws its gun when a clearly better one lies nearby.
- It thinks ahead in half the time and begins later, 10 to 20 milliseconds before it acts. So it answers what really happens and
  not what it expected a moment ago, with three and four fighters as well.
- Rounds that a player joins in the window of the bots are written down like those against one.

## 2026-12-31: what happens a moment later is heard and seen

- In the client without Unity the sounds and sparks that the game starts a moment later are there: the ring of a laser
  explosion and the sticky swords after their delay, the two lava snipers, the pumpkin where it hits, the laugh on
  Halloween maps, and the sparks that stay behind when the sword of light hits something.
- Sound waves stop at the side of the map and rings stop growing when they should, also for fights on a server.
- Of several clips, an effect plays the one that the fight has drawn, as in the game. The client drew its own before.
- A shot that plays the moves of a part starts what is below it. It started what was above.

## 2026-12-31: words as sharp as in the game

- In the client without Unity the edges of all letters are those of the game: their place, their sharpness and the way they
  mix with what is behind them. In the join room every pixel is now the same as in the game.
- The screen gets dark in the same steps as in the game when a box of the online side closes.

## 2026-12-31: the game's intro

- The client without Unity begins with the intro of the game: both logos with their sounds, then the curtain rises and the
  music starts. Any key or button skips it, as in the game. After a match it does not come again.

## 2026-12-31: old shots go with their map

- Arrows, spears and the blocks of the boss that a fight leaves behind shrink and are gone a second after the map changed,
  as in the game. They stayed for up to two minutes, and shots and fighters still ran into them.
- In the client without Unity the wave shot of the boss draws one glowing band behind it. It was a row of slanted bars.

## 2026-12-31: explosions throw their flames and smoke like in the game

- In the client without Unity the burning pieces of an explosion fly in all directions. They all lay on one line before,
  so that several plumes looked like one. The smoke behind them is as thick and as dense as in the game.
- Every particle is born from the same dice as in the game: in 12 explosions and on 8 maps recorded with fixed seeds, all
  have the same age, size and order in every frame, and the same place and speed except for the last digits of some.
- Sand, leaves and candle flames of maps begin as in the game, and wind already acts on what was there before the start.
- Whoever holds the saw of the boss carries its ring of glowing spikes, and a black hole sucks in as many splinters as it
  is large.

## 2026-12-31: the falling stone hits what it flies at

- The big stone that falls through the factory (map 19) no longer flies through fighters and weapons when it is fast. It stops
  at the first thing in its way and pushes it on, as in the game, so a fight there goes on as it does in the game.

## 2026-12-31: the last scripts of the maps

- In the client without Unity the wings of a hurt fighter turn red with the body, and the string of the bow has the color
  of the game.
- Without a network, lava and everything else that kills by touch also hurts a fighter who has no control at the moment.
- Five maps stay free of the zombies of the survival mode, as in the game.

## 2026-12-31: flames, snow and lightning like in the game

- In the client without Unity every gun has its muzzle flame. It was a dot, because the flame was turned to the camera
  and cut to a third of its size.
- Snow and sparks meet walls and platforms: snow lands, and shells tumble, bounce and stay on the floor.
- Lightning crackles around lasers.
- Dust falls from the bridges of the castle when somebody steps on them.
- Leaves, sand and fireflies drift in the wind and in the currents of the game, smoke rises as it does there, and about
  300 effects that never turned now do.

## 2026-12-31: bots that plan, and blocks that meet the punch

- A bot that thinks ahead compares whole plans and not only the next move: fight on, get away, go straight at the enemy,
  climb, wait behind a block, come from the air. With the first three it won 92 of 120 fights against the same bot without
  plans, and with all six 63 of 100 against the one with three.
- A bot blocks against the direction a punch or a shot comes from, not toward where the enemy stands. It meets almost twice as
  many, and hits back in the same moment.
- It no longer fires shots that hurt badly when they come back at somebody who can block them, and waits high up for the next
  weapon when it cannot reach the last one.

## 2026-12-31: bots that survive a gun and use their own

- In sight of a loaded gun a bot with bare hands blocks one time after the other, toward whoever holds it, also when somebody
  else is closer. It punches the weapon out of the hand when it gets there.
- With a gun it shoots from afar, through ice and through a wall that the barrel is in, and throws it up close. It throws
  swords and spears as well.
- A bot in the window thinks as long as it has time. With three fighters nearly half of its answers came too late before.
- How bots are changed and scored, how fights work and what was tried is in `crates/trainer/AGENTS.md`.

## 2026-12-31: loose crates and snakes as in the game

- A fighter who stands on two crates at once pushes off from the same one as in the game. On maps with loose crates a fight
  went another way from there on.
- Crates and barrels that come to rest together push the next thing that hits them in the order of the game.
- Snakes and everything else with luck in it come out of a weapon as in the game: before the shot is heard, not after it.
  The four snakes of a grenade all wake before the first of them makes a sound.

## 2026-12-31: guns that are swapped fly as in the game

- In the client without Unity a gun that is dropped for another one flies up like in the game, hovers over what lies below
  it also when that is another gun, and a fan or a flame thrower already works in the moment it is taken.
- A gun fires in the direction in which slow motion showed it last, not in the one it had before.
- The guns of the ghost maps are ghosts for the first 6 to 9 seconds, as in the game, and nobody can take them before.
- Chains look as thick as in the game while a map slides in.

## 2026-12-31: moving platforms are there to be seen

- In the client without Unity everything a map brings in while it is played is drawn: the blocks that slide through the
  factory and the ice, crates on a belt, rolling rocks, barrels and balls. They were solid but invisible.

## 2026-12-31: bots climb twice as high

- A bot that wants to go up punches upward as it jumps, which carries it 4.9 high instead of 2.2, at every frame rate. It
  punched at the ground before and got only 1.4. Half of all starts now reach a high place before the first weapon falls,
  also over platforms that come and go.

## 2026-12-31: the right thing in front

- In the client without Unity players, weapons, trails, sparks, texts and the map are drawn in one order, that of the
  game: grass and stones cover the feet that stand behind them, and where two fighters overlap the same one is in front.
- The lines of a fighter who was just hit are solid, as in the game.
- Letters no longer have a faint edge at the left of some of their stems.
- The name of a map comes and goes in the same frames as in the game. It was one frame early.

## 2026-12-31: bots that play as well in the window as in training

- A bot that thinks ahead moved the other fighter in its thoughts when it played in a window, and lost every round. It now
  moves its own.
- Bots play at every frame rate: trainings use one between 20 and 1,000 for most fights, uneven ones too.
- A bot waits high up on the side where the next weapon falls, meets it on its way down, takes it with a punch from as far as
  the arm reaches, and no longer throws loaded weapons away. It climbs walls to get over what stands in the way.
- Trainings meet rivals that each have their own style, among them one that shoots from afar. They save the mean of the last
  rounds, which is much stronger than the newest one, and make 2.5 times as many decisions a second.
- `sf-client GAME_DATA --bots FOLDER me-think` writes the rounds down, to see how a player wins.

## 2026-12-31: presents are wrapped

- In the client without Unity a weapon that falls on a Christmas map is a box in one of several papers that tips over and
  slides like in the game. It had the look of a present in one paper and still moved like the weapon inside.

## 2026-12-31: bullets leave the right trail

- In the client without Unity the glowing trail of a bullet begins at the muzzle and goes out when the bullet has hit, as
  in the game. It began too short and stayed as a dot in the air for up to ten seconds.

## 2026-12-31: blinking lasers, spikes and lava as in the game

- In the client without Unity a part that a map switches on while it is played is drawn: blinking lasers, spikes, lava
  pillars, chains. What was off when the map loaded stayed invisible.
- Sparks and smoke of a part that goes off vanish with it and start afresh when it comes back, and its sound plays only
  while it is on.

## 2026-12-31: the old map slides away

- In the client without Unity the old map slides out of the picture when the next one comes, as in the game. It vanished
  at once before.

## 2026-12-31: snakes are whole again

- In the client without Unity a snake is one smooth line with round ends, as in the game. Every second triangle of its
  body was missing.
## 2026-12-31: a bomb that counts down, and leaves in the air

- In the client without Unity the bomb of a factory map shows its seconds and kills everybody on its side when it goes
  off, as in the game. It did nothing to anybody before.
- Bushes lose leaves when somebody rushes through them.
- The guns that bosses leave behind look like ghosts while nobody can take them yet.
- The ghosts of some boss bullets turn with their bullet.

## 2026-12-31: players leave the room with the box

- In the client without Unity the players in a box for online play vanish when it closes, as in the game. They stayed in
  sight and kept moving until the lobby had loaded.

## 2026-12-31: the end of a round, one to one

- In the client without Unity the offer to subscribe to a map of the Workshop comes up when a round on it is over, and
  goes with the next map.
- Whoever a computer player kills counts as having killed themselves, as in the game's statistics.

## 2026-12-31: shakes and snakes at the right moment

- In the client without Unity the camera shakes in the same frame as in the game when a bullet hits early in its flight.
- A snake follows the player at once while a map of the editor is tried out.

## 2026-12-31: large maps are shown whole

- In the client without Unity a map from the level editor that is larger than usual is shown whole, with its background
  and the texts on the screen, and fighters die at its edge, not where a map of the usual size ends. Weapons fall from
  above the picture. The camera also moves in at the start, as in the game.

## 2026-12-31: a blocked bullet flies where the block points

- In the client without Unity a bullet that someone blocks turns along the angle of the block, as in the game, not along
  the aim of that moment.

## 2026-12-31: a burst reaches the others once

- In the client without Unity the later shots of a burst and those of the golden sword are no longer sent to the other
  players, whose games make them by themselves. A charged shot does the damage of the game to the last digit.

## 2026-12-31: a boss weapon can be taken with full hands

- Who holds a weapon already now takes the weapon of a boss that lies on the map, as in the game. Before, they had to drop
  their own first.

## 2026-12-31: backgrounds fade sprite by sprite

- In the client without Unity every picture of a background now comes and goes by its own color, as in the game.
- The menu's Editor button leaves the match and lets the music fade as in the game, and then goes back to the start: the
  editor has no screen in this client yet.

## 2026-12-31: a match plays with the keys that are bound

- In the client without Unity the keys chosen under Keybindings now count in a match, at once for whoever plays, and any
  bound key joins. They only changed the menu before.
- Gamepads go the way of the game's own controller library, with its dead zones, and are asked for every 16 ms as there.
- A second player on the same keyboard joins with Right Shift and takes the arrow keys. Until then they are the first
  player's, as in the game.

## 2026-12-31: levels from the game's own editor load

- The Rust client could not read a level that the game's editor had saved without a version, only those of the Workshop. It
  reads and writes them now byte for byte like the game.

## 2026-12-31: bushes sway

- In the client without Unity the bushes of 21 maps lean over when somebody runs through them and swing back, as in the
  game. They stood still before.

## 2026-12-31: blocking shows its shield

- In the client without Unity whoever blocks now has the two arcs of light in front of them, as in the game: they grow and
  blink as the block begins, turn with the aim, and get shorter the longer the block lasts.
- Weapons that hold themselves upright or turn to the ground, the drag of a fighter's limbs and what swings on them are the
  same to the last bit.

## 2026-12-31: crates and weapons lie where they lie, also online

- In the client without Unity everything that the host moves was moved twice in each frame: crates, ice and thrown weapons
  shot past their place and swung around it, by two metres with a ping of 20 ms. Now they arrive where the host has them.
- On a computer that stutters, or over a line that delivers in bursts, a crate could fly off, and one that got far enough
  down never came back. The places of things now reach the game as evenly as from a real host.

## 2026-12-31: bots that find their way, and a window to watch and fight them

- Bots train under every setting of a match and see much more: the way around walls, pits, lasers and other dangers, snakes,
  the real direction of a weapon, and what happened a moment ago. They begin with a few rules written by hand (block what
  is about to hit, run with punches, take weapons, shoot only when it hits) and learn from there. Trainings from before
  cannot go on.
- A bot can think ahead: it plays a dozen choices on for a moment and takes the best. Without more training such a bot won
  71 of 72 fights against itself. Trainings learn from what it finds.
- `sf-client GAME_DATA --bots FOLDER` shows the newest bot of a training in a window, with its generation, and
  `--bots FOLDER me-think` lets it fight whoever sits at the keyboard.
- `sf-client GAME_DATA --bot-joins HOST:PORT LOBBY FOLDER` lets a bot play in a lobby. It says in the chat that it is a bot.
- Bots fetch the weapons that lie on 19 of the maps from the start. They saw only those that fell from the sky before.

## 2026-12-31: the small scripts of maps to the last bit

- What a timer or a touch calls also happens on an object that is switched off, as in the game. It was lost before.
- A platform that the host lets fade begins in the same frame as in the game, not one frame early.
- What shrinks before it goes has exactly the size it has in the game.

## 2026-12-31: hits and wounds to the last bit

- Being hit takes the grip, makes weaker and draws blood exactly as in the game. Each was off in the last digit now and
  then, and some hits drew one drop of blood too many.

## 2026-12-31: kills, falls and wins count for the achievements

- The client without Unity counts what a player does for the 28 achievements of the game: kills in a row and in a round,
  the levels played and won, ricochets, falls and the rest. It does not talk to Steam yet, so none is unlocked there.
- Online a snake bites the player it saw nearest last, as in the game, also when the host sent it after someone else.

## 2026-12-30: the client without Unity plays every sound of a map

- Crates, stones and other things that fall are heard, each at its own pitch and from its side. They were silent before.
- Lasers sound higher or lower with the length of their beam, and chains get louder as fast as in the game.
- The music follows the frames of the game: songs, fading for a boss and the muffled sound of the menus are calculated as
  in the game.

## 2026-12-30: the online lobby in the client without Unity

- The join room changes when a match goes online, as in the game: the waiting text and the lever with "RANDOM PLAYERS CAN
  JOIN" come, and the text of the local side and the way to the other side close. It was empty before.
- On a server the text says "WAITING FOR PLAYERS" on purpose, not "INVITE YOUR FRIENDS THROUGH STEAM": nobody can be
  invited there through Steam.

## 2026-12-30: bots that learn by fighting each other

- `sf-train` lets bots learn Stick Fight from nothing: many matches at once on the game's own maps, against themselves and
  against older bots. A training can be stopped and goes on later, and two bots can be compared over many fights. No bot
  plays in a lobby yet. [How to start it](docs/DEVELOPMENT.md#working-on-it).
- `sf-train compare` also says how each bot fights, and lets a bot fight a fixed opponent written by hand (`sparring`).

## 2026-12-30: weapons that are taken on the way to the next map

- Who picks up a weapon while flying to the next map takes it along like the own limbs, held still until the landing. It
  fell behind before, and the arm that holds it stood otherwise after the landing.
- The aim follows the player at the end of each frame of the flight, as in the game, not in the middle of it.
- What a weapon reaches while it is used, such as the flames of a flamethrower, starts switched off, and the weapon is
  weighed again when it comes on. It counted as on from the start before, so it stayed off when it was used at once.
- The beam of a laser gun is aimed once, at the end of a frame. It was aimed right after the gun was taken as well, which
  turned the gun by a last digit.
- Recorded matches press a button only when it was up in the frame before, as the real game counts it.

## 2026-12-30: what stands on lava pillars and other held things

- Contacts with two parts of the same pillar, platform or barrel are solved one by one, as in the game. They were put
  together before, which dropped some of their points and threw whoever was stuck between two parts another way.
- Contacts with a held thing that still moves keep their numbers until the next step when a round ends.

## 2026-12-30: blocks that wake while others come to rest

- A block that wakes in the step in which another one falls asleep gets its contact numbers, as in the game. They decide
  the order in which contacts are solved and which limb touches the edge of a map first.

## 2026-12-30: falling platforms and slow motion

- Platforms that begin to fall in the same frame get their random pushes in the order in which they were stepped on, as in
  the game. They went by the order of the map before, and swapped them.
- Platforms and barrels that a script moves are shown between two steps in slow motion like everything else. They stood
  still until the next step before, by less than a pixel.

## 2026-12-30: heavy blocks after a map change

- Bodies and colliders get the numbers of the game when a map comes or goes, and with them the order in which their
  contacts are solved. Heavy blocks that touch several others, such as those between the walls of ice, move as in the
  game on every map of a match. Before, that was so only on the first ones.

## 2026-12-30: buttons pressed while a map loads

- A button that goes down in the frame in which the next map has loaded does nothing, as in the game, which reads all
  buttons twice in that frame. A button that is held still counts.
- The delayed sound of a step and the delayed shots of a weapon come after everything has updated. They drew their random
  numbers too early before, which also moved the time at which the first weapon of a round falls.

## 2026-12-30: the treadmills and the spawners

- A treadmill pushes the way of the side on which a player's head is, and with the drag the limbs have in that frame. It
  went by the left leg before, so whoever lay across its edge was thrown the wrong way.
- The scripts of the players run before those of the map, and those of the weapons in the hands after both, as in the game.
- What draws a number when it starts, such as the spawners that push players off the treadmills, gets it in the order of
  the game. The first pusher came from another place and at another time before.

## 2026-12-30: dust, clips and the countdown draw their numbers as well

- Dust that someone rushes through, the clip of an explosion, a black hole or a snake, breaking ice, the paper of a present
  and the digits of the countdown draw from the generator of the match now. Recorded matches end every frame of the fight
  with the same state as the game.
- The clip of breaking ice is the one that the map has drawn. Before, the client picked one by itself.
- The weapon in a hand is updated after the scripts of all players, as in the game. It was updated together with the one
  who holds it, so a saw shook the camera otherwise when the other player jumped in the same frame.

## 2026-12-30: matches on maps nobody picked

- Two scripted players now play random matches in the real game and here. Most of those tried so far are the same to the
  last frame, about twenty seconds each. What made them come apart:
- Pieces of a map that are held while it slides in, chains above all, come loose in the order of the engine again when the
  map has many of them. That changed where they, and whoever stands on them, came to rest.
- When two pieces are equally high, the one that the engine meets first is met first here too.
- A button that is pressed in the frame in which the players leave the room counts, as in the game. It was lost before.

## 2026-12-30: crates slide as in the game when a touch next to them ends

- Up to four touches are solved together. When one of them ends, the others go on with the grip of their neighbours, as in
  the game's engine, but each keeps the friction of its own surfaces. Here they took over that of the neighbour as well.

## 2026-12-30: one generator for every random number, as in the game

- Everything of a match draws from one generator now, in the order of the game: where guns fall, which map comes next, how
  pellets scatter, how long the ground of a desert map takes to rise, how the camera shakes, which clip is played and how
  high it sounds. There were several before, so no match could go like the one it is compared with.
- Recorded matches keep the state of the generator in every frame. So shots scatter in them as they do in the game, and
  the comparison counts the frames in which both end with the same state.
- Which clip is played is chosen where the script plays it, and the client plays that one: steps, jumps, landings, swings,
  hits, blocks, throws, shots and guns that are drawn or put away. Steps are heard a tenth of a second later, as in the
  game, and a gun that is dropped, a weapon that is parried and a bullet that hits have the sounds and the pitch of the game.
- The sparks of a parry are where the game has them, each a bit away from the hit.
- With real scatter in the recordings, more came to light. A weapon of the boss that turns into the next one is in the
  hand in the same frame, held by every grab that still runs. Two weapons that hit each other push the camera in the order
  of the engine. What is made in a step starts after the hits of that step, and the saw sends its rays before it turns.

## 2026-12-30: the golden swords that strike

- The swords that the golden sword and the small holy gun send fly in from far away and grow in their first second, with
  the sparks at their end, as in the game. They were there at once in their full size before.

## 2026-12-30: the lids of the online boxes

- The two lids of each box in the online room move with the game's own animation: they hang open, and close when everyone
  has been in the box for half a second, while the particles above it play. They stayed open before.
- A player who runs into a lid, stands on it or is shut in by it moves as in the game. A new recorded match, a walk through
  the door and into a box, is exact in all its 659 frames.
- After a move of a whole player at once the hip comes back into the plane as in the game, and its collider with it.

## 2026-12-30: crates and doors move as in the game in a whole fight

- The crates of the ten desert maps, twelve on a western map and twenty on a winter map are drawn between their last two
  steps, as in the game. Slow motion turns that on for everything and off again at its end. The crates of a map that waited
  through the end of it came in with other last digits, and moved the players with them.
- A crate that is hit hard pushes the camera (`ShakeOnImpact`, on 559 crates). When a player lands on one, that undoes the
  push of the landing, so the camera stays still there as in the game. The sound of the crate is still missing.
- A chain or door that hangs still stays still: numbers too small for the engine become zero.
- Scripts of a map that slides in run from the last to the first, and those of the start room from the first to the last.
- A map that goes gives the engine's numbers back in the order of the game, so the crates of the next map lie the same.
- One more recorded match, over two desert maps with 24 and 90 crates, is exact in all its 640 steps.

## 2026-12-30: guns that are taken again

- Thrown guns that a player picks up again, by hand, by touch or out of a black hole, now move as in the game to the last
  bit, also in slow motion. All 85 results of the recorded matches are exact; two of the black hole match were not.
- Four new recorded matches with guns that are thrown, dropped at the feet, taken far from the hand and pulled out of the
  hole.
- Touches reach the scripts in the order of the game: all that two bodies share at once, both of them in turn. The kicks
  of the camera and the damage of several players in one step follow from that.
- A part that hangs from a loose gun wakes and moves as in the game. While it slept, it changed the last bits of everyone.

## 2026-12-30: a newcomer sees the guns that lie around

- Who joins while a round runs is told which guns fell from the sky or were dropped before. They were missing on that
  screen, and others picked up something that could not be seen there.
- In the game itself a newcomer gets the wrong gun for ten kinds, and none for the laser, the god pistol and the flying snake.
  Here it is always the gun that lies there.
- The place of a gun is sent five times a second also when it lies still, as in the game, so one that was missed is
  corrected.

## 2026-12-30: several players at one computer

- Up to four players at one computer join an online lobby together, as in the game: one request, one welcome, a seat for
  each of them under the same Steam ID. Only the first got one before.
- Each of them spawns, moves, hits, picks up, throws and dies alone. One message makes them all ready, and all leave
  together. When there are not enough seats for all, nobody of them gets in.
- Everybody hears of a newcomer when the seat is given and not only when the body appears.
- The Rust client still asks for one seat (#478).

## 2026-12-30: the online side of the join room

- The room behind the door is there: its floor and walls, the two boxes with their signs, and the counter on the way back.
  Whoever went through the door fell out of the room before.
- The camera follows to the other side, and so does the view when everyone comes back.
- Once everyone has been in a box for half a second it closes. Without Steam the game then goes dark, says "STEAM is not
  initialized" and starts over, and so does the Rust client.
- Whoever goes through the door runs on there as in the game to the last digit.
- In matches the search trees of the engine are now ready in the same frame as in the game, in all 6,281 frames of five
  matches.

## 2026-12-30: what sticks

- A rocket, blade or flame that sticks to something that breaks stays where it is, and one on a player who goes is gone,
  as in the game. It vanished in both cases.
- What sticks to a turned or stretched part of a map keeps its place on it to the last digit.

## 2026-12-30: who an explosion belongs to

- Only a thing with a fuse, such as a grenade, tells its explosion who threw it. A death by the spray or by a fire that sticks
  counts for nobody, as in the game.
- An event sets off the explosion it names and no longer every one on the same object.

## 2026-12-30: black holes to the digit

- A black hole goes through everything there is in the order of the game, and pulls what fell from the sky or is dropped
  beside it twice as hard as other guns. It pulled every gun twice as hard before.
- It lets go when the match ends. It went on pulling while the map left.
- Its shake takes three numbers from the game's generator, and a shot that breaks a piece shakes the camera in the same
  step, one step earlier than before.
- In a recorded match on a map with 65 breaking pieces and five guns the match, the camera, every piece, every gun and
  every shot are the same here in all 1,082 frames, bit for bit. The players are up to frame 582, when one of them picks
  a gun up beside the ice (#513).

## 2026-12-30: a full lobby says so

- Who joins a lobby whose four seats are taken gets the game's own refusal, and the Rust client says that there is no free
  seat. It waited without a word before.

## 2026-12-30: walls, shells and the mouse in the order of what a shot meets

- A shot meets walls, blocks of other shots and guns in the game's order also while shells fly and while the mouse is
  outside the window: Unity casts rays of its own then, and each one brings the engine's list up to date.
- The order of the moving parts is the same here in all 6,250 recorded frames of five new matches with all guns of the
  boss, that of the walls in 6,222.
- The recorder no longer closes the other games of a run when the first one ends.

## 2026-12-29: the walls of the boss are solid

- The blocks that two guns of the boss fire stop bullets, guns and players on their way. Bullets and players went
  through them before.
- A block that is shot vanishes with its bullet, and one that reaches a wall is gone there.
- The arrow of the bow and the shots of a few other guns have their block as well.
- Two recorded matches with these walls play the same here in all 1,817 frames, bit for bit; one of them followed the
  game for 863 of 1,188 frames before.

## 2026-12-29: what a shot meets first

- A shot whose way crosses several parts of a gun in the air meets them in the game's order, so it ends at the same place
  to the last digit. The order comes from how the engine keeps the shapes that are new in its search tree: it is the same
  here in every one of 6,298 recorded frames of five matches.

## 2026-12-29: guns that lie on a map after a map change

- A map that goes is held body by body in the order of its file, and a script that joins later runs behind all others, as
  in the engine. Both decide in which order contacts are solved on the next map.
- A gun that lies on a map and shrinks keeps its turn, also when some of its axes are frozen.
- Guns and bodies of the map are the same here in every frame of a match that comes back to the same map, bit for bit.
  They were off by the last digits after the first map change, 1,162 of 1,277 frames were the same.

## 2026-12-29: the same boss a second time

- Whoever becomes the boss again in a later round moves as in the game to the last digit: its wings beat once more in
  the frame that takes them off, and a gun it takes again starts without the speed it had before the map changed.
- In a recorded match with two such rounds both players are the same here in all 1,277 frames, bit for bit.

## 2026-12-29: the waves and the ring of the boss

- The waves of the boss run along the ground to both sides and hurt everyone they pass once: 35 damage and a push up.
- Three seconds after the ring of the boss appears on the ground, everyone who is not in it and cannot fly is dead.
- The hand of the boss goes to its gun and no longer beside it.
- A gun that lies on a map pushes the camera down when it lands. It pushed it up.
- Two recorded matches with them play the same here in all 1,738 frames, bit for bit.

## 2026-12-29: the guns of the boss

- A gun of the boss hides after its shot and grows back once it is ready.
- The saw of the boss has its shell: it burns whoever touches it, 35 damage and a push, and shots bounce off it.
- Shots of the ring, the waves and the bouncing gun pass what they pass in the game. They hit players and guns before.
- The boss's laser goes there and back within a frame and pushes along the way it points.
- A dropped gun flies and lands as in the game, and one that falls from the sky gets solid at the right moment.
- A player who stands still keeps the contacts of the feet for exactly as long as in the game, and a bullet pushes a gun
  to the last digit as hard: the engine tells a mass of 60 as 59.999996.
- Two recorded matches with six guns of the boss play the same here in all 2,208 frames, bit for bit.
- Of 2,073,600 pixels, 334 are wrong in a frame with a gun that hides, 423,190 before.

## 2026-12-29: all ten laser maps are the game's

- Things that hang swing, stop and turn over as in the game when players climb on them. They held on to players' feet
  before, because the game forgets such a contact each time a laser beam changes its length.
- While a map slides in or out, a copy stands in for each thing that hangs, and its laser stops at whoever is in the way.
- The screen shows these copies too: hanging lasers came in only once the map stood still.
- A recorded match over all ten laser maps plays the same here in all 3,643 frames, bit for bit.

## 2026-12-29: the parts of a shot answer a hit and a bounce

- Parts of a shot appear, vanish, grow and give off sparks when the shot hits or bounces, as in the game: the needles of
  the boss's bullets grow and pulse, and the blocks of its walls vanish where they hit.
- Sparks and trails of the boss's bullets have their full size. They were drawn half as big.

## 2026-12-29: the look and the music of the boss

- The boss wears its pumpkin and two wings of glowing particles that beat, in the color of its weapon.
- Its health bar, the name of its phase, the ring that fills until the next phase and the countdown show as in the game,
  and its music starts when somebody takes its weapon. As in the game, the music also starts when the map leaves with
  the weapon still on it. A recorded match with two bosses plays the same here in all 1,624 frames, bit for bit.
- A player who is hit turns red in the same frame as in the game, one frame later than before.
- Bars and texts lie behind the things of a map that are nearer, and the guns of the boss point where it aims.

## 2026-12-29: lasers of the maps hurt

- The beams of the ten laser maps burn and hold whoever touches them, as in the game: 1,000 damage a second. Players
  walked through them before.
- What a map marks for it shrinks away when the map leaves, on 25 maps. It slid out with the map before.
- The camera shakes in slow motion as strongly as in the game.
- A recorded match of the game over the first three laser maps plays the same here in all 1,435 frames, bit for bit.

## 2026-12-29: the boss of the Halloween maps

- Whoever takes the boss's weapon on Halloween2, 5, 8 and 11 becomes the boss: they fly with beating wings instead of
  walking, have 250 or 500 health and as much again for each other player, wake everyone who is dead, and lose it all at
  the next map. Weapons that only hurt a boss pass through the others while one is alive. Three recorded fights with a
  boss are the same as in the game to the last bit.

## 2026-12-29: bots get observations, fair actions and rewards

- `TrainingMatch` queues actions per player, limits aim by angle, and returns damage, kills, deaths and round wins per
  player. Observations use one direct fixed-size buffer relative to the observing player, with limbs, projectiles, loose
  weapons and ground rays. `step_many` advances matches on all cores into caller-provided float buffers, and
  `match_speed observations COUNT` measures the buffer cost.

## 2026-12-29: the statistics after thirty maps

- The level that comes after thirty maps says who has the most and the fewest kills, falls, hits, weapons, shots,
  punches, blocks, misses and stolen crowns, letter by letter as in the game. It was empty before, and most of it was not
  counted. The words are read from the installed game.

## 2026-12-29: online matches run in the ported game

- An online match runs in the same `sf-game::Game` as a local one: rounds, the countdown, the travel to the next map,
  who joins in the middle, the crown and the wins are the game's own functions. The client's simplified rounds and
  travel are gone, and one piece of code draws both kinds of match.
- Weapons that lie on a map come with it instead of hanging in the air before it arrives, and leave with it.
- Different from the game on purpose: when the server changes the map while a change is under way, the last one counts.
  The game loads both, and each player could end up on another map.
- Two clients on a server with 15, 150 and 300 milliseconds and up to 5 percent loss see the same maps, rounds, deaths
  and winners.

## 2026-12-29: weapons that lie on a map can be picked up

- In a match on one computer, the weapons that 21 of the maps start with could not be picked up. Now they can, one second
  after the map starts, and one that never runs out stays there and can be taken again after two seconds.

## 2026-12-29: a fading copy stays behind

- Who blinks with the dagger, or changes sides in the start room, leaves a copy that fades within half a second.

## 2026-12-29: aiming as in the game

- The mouse aims from the place of the aim itself and in every frame, also while the camera shakes and when the cursor
  is close to the player; before, it then fell back to the direction of the movement keys.
- Online, the client reports the own death every two seconds while it lasts, as the game does, so a lost message no longer
  leaves the player standing for others.
- Who punches with the keyboard aims with W, A, S and D until the mouse moves, and the client follows whichever was used
  last, the gamepad or the keyboard and mouse.

## 2026-12-29: saved pictures keep their colors on X11

- Offscreen BGRA textures are converted to RGBA before PNG output, so saved pictures no longer swap red and blue in an X11 window. A channel-order regression test covers both formats.

## 2026-12-29: weapons that lie around are the game's own class

- `WeaponPickUp` is ported one to one: lying, falling, flying, hitting and being picked up. All recorded fights, maps
  and the recorded match stay exact.
- Found on the way: a weapon that stays when it is taken could be taken again after half a second instead of two; a
  thrown weapon spared its thrower one frame too long; the option to pick up with full hands works.

## 2026-12-29: matches can be cloned, reset and stepped for bot training

- `sf-game::TrainingMatch` owns a match value with its own seeded random state and per-player inputs. A fixed-delta `step`, normal time-scale `frame`, explicit frame end, reset and deterministic fingerprints make many combat-bot matches reproducible. The `match_speed` example uses the same wrapper without changing its output format.

## 2026-12-29: pair lists reuse their workspace

- `Scene::find_pairs` and `Scene::step` reuse their pair and step vectors and sets instead of allocating them on every step. All recorded fights, maps, match fingerprints and pictures stay exact. The release benchmark improves from 96.9 to 96.2 microseconds a frame on one core, and from 137,035 to 142,460 frames a second with 24 matches.

## 2026-12-29: health and damage are the game's own classes

- `HealthHandler` and `BodyPart` are ported one to one, and every punch, bullet, explosion, beam, flame, fall and throw
  goes through them. The recorded fights are now also compared in each player's health, block, weapon, aim and timers:
  all 152 are the same to the last bit in every step.
- Online the player's own death waits for the server's answer, as in the game, and every client reports the damage that
  nobody caused.
- Found on the way: 13 weapons of the boss protected their owner from hits on them; a shield was lost when a bullet met
  its inner part; a thrown weapon that hit a weapon pushed the wrong things; someone killed by a flame counted for its
  owner; explosions drew blood and throws did not; a heavy piece did not crush someone who lay below it; the strength of
  a block was one frame ahead; an explosion added up its damage in another order.

## 2026-12-29: game options use the game's mappings

- OptionsHolder now maps saved preferences, display settings, health, regeneration and weapon spawn modes, and reads and writes the four-byte network options payload. Unknown network values remain visible instead of being silently replaced.

## 2026-12-29: weapon choices follow the menu

- Weapon categories and individual weapons keep separate saved choices in the game's `Actives` format. Pause-menu toggle and selector events drive those choices, and random drops use only active categories and weapons.

## 2026-12-29: weapons in the hand are the game's own classes

- `Weapon` and the rest of `Fighting` are ported one to one: shooting, running out, picking up, grabbing, dropping and
  throwing. All recorded fights, maps and the recorded match stay exact.
- Found on the way: a flame thrower or fan that ran out was gone a frame too early, and the last shot of a weapon that is
  lost with it did not push its owner back.

## 2026-12-29: online fights stay in their plane

- The two invisible walls in front of and behind a fight are there in online fights as well, in the client and in the
  server's world. Without them a limb that was thrown sideways got 1.2 units out of the plane; now it stays within 0.8.
  Both open the game's own start scene for it, without its room.
- When the first fight of a local match begins, the colliders of the start room go off at once, as in the game. Its list
  named other objects.

## 2026-12-29: punching, hitting and blocking are the game's own classes

- `Fighting`, `PunchForce`, `BlockHandler` and `BlockAnimation` are ported one to one, the second part of #302. All
  recorded fights, maps and the recorded match stay exact.
- Found on the way: a player with a weapon who held the block button raised the hands and could not shoot; in the game a
  block needs empty hands. Flame throwers and other energy weapons did not run for players on other computers. The time
  between two hits did not pass for someone who was lying down.

## 2026-12-29: matches run almost twice as fast

- A frame of a match takes 124 instead of 227 microseconds on one core, and 24 matches at once make 135,000 instead of
  73,000 frames a second (Core i7-13700K). No bit of a match changes: the physics now solves four joints or contacts at
  once as the engine does, and keeps what did not move.
- `match_speed` prints a fingerprint of 16 fixed matches, which shows whether a change alters any bit of 320,000 frames.

## 2026-12-29: players move with the game's own classes

- Standing, walking, jumping, balance and drag are one file per class of the game now, with its names and steps. All
  recorded fights, maps and the recorded match stay exact. This is the first part of #302.
- Found on the way: someone who jumps on another computer kept running and jumping off a wall until the next message; in
  the game only a small jump is left after the first frame. The camera no longer shakes for a death in lava, and for one
  at the edge it shakes away from the limb that touched it. While a chat message is typed, a player stands still.

## 2026-12-29: pictures are compared with what players see

- The recorders keep the frame the game draws itself, at 1920x1080, instead of drawing it again after its end. All 123
  levels are recorded anew, and every pixel of them is the same. In the match, every frame is the same in more than 99.8%
  of its pixels.
- The client no longer rounds the picture to 8 bits between the camera of the game and the camera of the menu, as the
  engine does not either. That was half of all pixels, by one step.
- Maps, menus and texts take the step that waits for the end of a frame after the picture. The words for the winner grew
  one step too early.

## 2026-12-29: a second thread for pictures

- A second thread sends off a picture while the next one is calculated. In a match with two players that is 75% more
  pictures a second on a busy computer (860 to 1,507 on average, up to 1,972), and every picture is the same. The main
  thread waits when it is one picture ahead, so the time from a key to the picture does not grow.

## 2026-12-29: twice as many pictures a second

- The client draws a match with two players at about 1,500 instead of 750 pictures a second (1920x1080, RTX 4070 Ti),
  and every picture is the same. It keeps what does not change: the closed menu, which was drawn above the picture all
  the time, the bindings of the image effects, and the buffers of everything that moves.
- `sf-client --speed` plays a recorded match as fast as the computer can draw it and prints the pictures a second.
- The image effects round the same way however long the client runs. The graphics driver compiles a shader again when its
  settings stay the same for some pictures, which changed single pixels by one step.

## 2026-12-29: win counts follow the canvas

- The WinCounter canvas now follows Show Wins, player slots and winner events, with visibility and refresh tests.
  Persisted online win history remains open in #304.

## 2026-12-29: a whole match is exact

- A recorded match over three maps is now the same as in the real game from its first frame to its last, bit for bit:
  every limb of both players, every weapon that lies around, time, wins and deaths. Two recordings of it with different
  frame times are, with a kill, a weapon that is picked up, and two flights to the next map.
- A weapon is in the hand in the step that touches it, and the dead drop theirs in the moment they die.
- Weapons that land shake the camera, also in a match without a server.
- A foot on two blocks stands on the same one as in the game. What is held between two maps keeps its joints in the
  order of the engine. What is blown out of the start room is gone after five seconds.

## 2026-12-29: lines have the engine's shape

- Limbs, strings and trails are built the way the engine builds a line: one strip with its own corners and round ends.
  35% fewer pixels of the start room with two players differ from the real game, and in a punch none is more than 5 of
  255 steps off.

## 2026-12-29: a match looks like the game's, frame by frame

- `character-recorder` saves pictures of a recorded match in the real game, `sf-client --match` draws the same frames, and
  `compare_frames` counts the pixels that differ. The start room with two players is the same in 99.92% of its pixels, a
  map with players and a weapon on it in 99.88%.
- Found and fixed that way: a hit turns a player red; the camera shook to the wrong side; the text of the room lies behind
  the players; heads run ahead of their bodies on the way to the next map, and the crown follows a frame later; only the
  sprite behind a map fades in and out, at the game's moments; letters and sprites keep their colors in bytes.
- The map's name and author now appear when the old map leaves and fade at the game's timing. Custom map author lookup
  remains open.

## 2026-12-29: local matches without a server

- The client plays local matches with `sf-game`, the game's own match: slow motion after the last hit, players who fly to
  the next map, the old map that slides out, weapons that shrink, the crown and the words for the winner all come from
  the game's code. It used to run a server and one connection per player for that.
- Pausing a local match stops time, as in the game.
- Online play draws a fight with the same code (`fight.rs`, `show.rs`), and smooths slow motion the way the engine does.

## 2026-12-29: slow motion is exact

- During slow motion the game shows every object between its last two steps, and the scripts read those places. `sf-game`
  does the same, with the engine's own clock. A recorded match is now the same to the last digit from the join room
  through the first kill and its slow motion.
- Weapons and devices that lie around shrink for a second when the map changes instead of vanishing at once, and bullets
  fly on. Every loose weapon of the recorded match is the same in every frame.
- `character-recorder` notes the exact clock and all loose weapons of a match.

## 2026-12-29: the music handler follows the game

- Music now has two special sources with independent fades, explicit start and stop, fade-out, and menu or pause
  low-pass filtering, with regression tests.

## 2026-12-29: map sound events reach the audio mixer

- Ghost platform switches, breaking ice and flowing lava now use the game's own clips. Ghost and ice sounds keep their
  cooldowns, and lava volume eases toward the game's target.

## 2026-12-29: every map is exact

- All 120 maps now move exactly as in the real game, bit for bit, from their arrival on for ten seconds: every crate,
  chain, bomb, explosive and snake. Factory5, Western4, Xmas8 and Xmas17 were the last ones.
- Bombs and other things with a special material bounced and slid with the wrong friction. Two of the four ways to mix the
  friction of two things were swapped when the game's files were read.
- What is woken by a touch, and what grows while it lies on something, moves on as in the game.
- Players that are carried to the next map, and the held parts of a sliding map, get the same tiny spin from rounding as
  in the game.

## 2026-12-29: a match without a server

- New crate `sf-game`: the game's own `GameManager`, `ControllerHandler`, choice of maps and weapon drops, from the join
  room to the next map, without a window or a network. The client still plays local matches through the server; it moves
  over next.
- `character-recorder` also records whole local matches of the real game. Over three maps every value of the match is the
  same in every frame: slow motion, map changes, weapon timer, wins and deaths. The players are the same to the last digit
  from the join room through two kills and a fight on a map, for 1,331 frames, when the game does not smooth bodies in
  slow motion. That smoothing is not ported yet.
- Found that way: the room has two invisible walls that keep everyone in one plane, and is turned by a tiny angle; nobody
  stands up while time runs below a tenth; a held body forgets its forces, and its colliders are made again when it is
  held or let go.

## 2026-12-29: editor input and loaded-map state follow the game

- EditorLoadSaveUI now toggles keyboard input on selection and updates or clears the loaded-map text with tests.

## 2026-12-29: editor name validation follows the game

- EditorLoadSaveUI now rejects empty names and invalid filename characters and returns the game's error messages, with
  tests.

## 2026-12-29: ghost platforms and lava look like the game's

- A switched-off platform of the Halloween maps is see-through, and the lava of the Lava maps runs down its pillars. Both
  were seen beside the real game on Halloween1 and Lava3.
- The particles of a map move with the thing they belong to.

## 2026-12-29: editor saveable objects keep their network IDs

- LevelManager now converts placed objects and mirrors with the game's shared network ID sequence, with tests for mirror
  inclusion and ID order.

## 2026-12-29: editor load and save state follows the filesystem

- The client now checks overwrite and publish states, creates the custom-level folder, deletes levels and tracks the loaded
  map and touched flag with filesystem tests.

## 2026-12-29: editor snapping follows the game's axes

- `SnapPosition` now clamps face snaps, applies axis-specific differences and uses the game's corner and face threshold
  rules, with vector tests.

## 2026-12-29: custom levels can be written

- The client can serialize `CustomLevel` data with the game's BinaryFormatter layout, including object IDs, list capacities
  and null padding. The editor fixture is reproduced byte for byte, and empty levels round-trip.

## 2026-12-29: thrown-in things run the game's scripts

- What a map or a shot throws in (rockets, grenades, glue, black holes, snakes, explosions) runs the same ports of the
  game's scripts as the maps now. The server's own second version of them is gone.
- The picture of a snake's head follows its body, and a laser's length comes from the game's own ray. Western6, Western7
  and Western8 are exact with every part of their snakes: 116 of 120.

## 2026-12-29: the audio manager follows the volume curve

- The client’s audio manager now follows the game’s volume curve and smooths master, music, effects and black-hole levels
  over unscaled time.

## 2026-12-29: snakes on maps, to the last digit

- The snake's script is a port of the game's class now. A thing that a map throws in starts to live one frame after it was
  made, as in the engine: the snakes of Western6 woke up a frame too early before. Every body of them moves exactly as in
  the game now.
- The comparison also checks every part of a snake, not only its place. The picture of the head does not follow the body
  yet, so three maps with snakes are not exact: 113 of 120.

## 2026-12-29: the client starts like the game

- `sf-client GAME_DATA` opens the join room with its texts: press a button to join, kill your friends to start. The menu
  stays closed. `--local` is gone, because this is what it did. A level number behind the folder opens the map viewer.
- Escape and a controller's Start open and close the menu, and Escape goes back one step inside it. Nothing quits any more
  except QUIT GAME; MAIN MENU goes back to the join room.
- The menu is a port of the game's `PauseManager`: it slides open and closed, buttons turn black under the mouse, and the
  picture behind it goes dark. The blur behind it is still missing. In a local match the fight still goes on behind the
  menu.
- A line break at the end of a text no longer makes it smaller.

## 2026-12-29: map updates survive a network burst

- Several world updates can arrive between two client steps. They no longer divide by zero or leave a moving object with
  an invalid place; a regression covers repeated updates at the same clock.

## 2026-12-29: maps look exactly like the game's

- The client has the second camera of the game now, with its own effects over the whole picture. That is the darker,
  harder look of the real game: contrast, colour fringes, a dark rim and smooth edges.
- All 123 levels are identical to the real game on the same graphics card, pixel for pixel: without effects, after the
  main camera and as shown on the screen. The comparison has no tolerance any more. Particles and the start room's menus
  are not part of it yet.
- What lies on top at equal depth follows the engine's own order.
- `--shot` is gone; `--pictures` saves the same picture and more.

## 2026-12-28: crates on the belts of Factory12

- A thing that a spawner threw in moves on a belt exactly as in the game, and the crates of Factory12 leave with the
  screen in local play. The map is exact: 115 of 120 now.

## 2026-12-28: shots, class by class

- Bullets are ports of the game's classes now, one file for each class. All 152 recorded fights stay exact.
- Fixed: online, a shot pushed a crate twice, once on the server and once when the shooter's game told it.
- A shot flies on through glue. The shots of the Halloween guns start small and grow when they reach full damage.

## 2026-12-28: map scripts, class by class

- The scripts of the maps are ports of the game's classes now, one file for each class. They start in the order of the
  level file and run from the last one to the first, as in the engine. That makes Lava3 and Lava4 exact: 114 of 120 maps
  from their arrival on, up from 112.
- The camera shakes when a piece breaks others loose.

## 2026-12-28: the maps live in the client

- The client computes the whole map on every machine, as the game does. Before, only what the server moved was in
  motion: chains hung still, and lava, ghosts, pillars and falling platforms stood where the level file has them.
- What the host moves glides between two messages, ghost platforms and pillars follow the host, and pieces break and
  are reported.

## 2026-12-28: local play is as quiet as the game

- In local play the server no longer greets players or warns them about their client.

## 2026-12-28: two players receive the same world snapshots

- The Rust client now sends the game's input and session packets, so the server can route world snapshots to both players
  through delayed and lossy connections. Round IDs keep delayed map changes from restarting a loaded map, while same-map
  restarts still reload. Regressions cover input encoding, snapshot delivery, and map acknowledgement.

## 2026-12-28: the progress map counts every function of the game

- The first map now holds every class and method of the game's own code, read from its library, including methods that
  were previously omitted. A Rust counterpart is yellow until bit-for-bit proof is recorded; own versions and missing
  methods stay open, and nothing is skipped. The list that was kept by hand had missed whole parts, such as the room the
  game starts in. Proof rows name the comparison that establishes bit-for-bit equality.

## 2026-12-28: maps slide in as in the game

- While a map slides in, its crates, barrels and chains are moved and rounded in every frame exactly as in the game.
- A weapon that a map throws in becomes solid one frame later, as in the game.
- Castle10, Desert4, 7, 8 and 9, Western3 and Xmas6 are the game's to the last bit from their arrival on: 112 of 120
  maps. Without the arrival it is 117 of 120.

## 2026-12-28: the first maps look exactly like the game's

- Backgrounds and other tinted pictures have the game's own color steps. They were up to one step too bright.
- The first moment of 14 levels is the same picture as in the game: no color of any pixel is more than one step off. The
  progress map matches the pictures by the names of the maps now.

## 2026-12-28: the chains of the Castle maps hang as in the game

- When a map is let go, its chains are weighed, held and joined in the game's order, and a link with two breakable parts
  is let go like any other.
- Castle11, 12, 13, 14, 16, 17 and 18, Desert3, Lava8 and Winter8 are the game's to the last bit from their arrival on:
  105 of 120 maps.

## 2026-12-28: what the maps throw in is the game's

- Pushers, crates, grenades and snowballs come from the maps' spawners in the game's own order, and snowballs come in
  random sizes. What is thrown in moves in its first frame already.
- Factory6, 10 and 11, Laser6, Winter13, Xmas1 and Xmas18 are the game's to the last bit from their arrival on: 95 of
  120 maps.

## 2026-12-28: the faces of Halloween move

- The trees and the pumpkin of the Halloween maps move their faces, eyes and mouths as in the game, and the pumpkin maps
  count down with digits of their own.
- A ghost platform that appears starts to grow one frame later, as in the game.
- What an explosion hits moves on in the same frame, and a body that changes its size is put exactly where its object
  is.
- All eleven Halloween maps and Western2 are the game's to the last bit from their arrival on: 89 of 120 maps.

## 2026-12-28: final-pass dithering and filtering

- The client now uses the game's 64 blue-noise textures and Unity's random sequence, with repeatable seeded picture captures.
  Maps 102 and 103 are fully alike, and 99.7% of all 514,252,800 plain and final pixel comparisons are within one step.
  Anisotropic filtering is enabled for smoothly filtered textures; the remaining sprite-edge differences stay open.

## 2026-12-28: crates get the game's numbers when a map is let go

- The crates of the desert write their layer in every frame, and each time the game filters their contacts again. Those
  now come first when the map is let go, and a body gives its contacts up in the engine's order. In all seven desert
  maps compared contact by contact, every contact now has the game's own number.
- Desert1, 2, 5, 6 and 10 are the game's to the last bit from their arrival on: 77 of 120 maps.

## 2026-12-28: picture comparisons recorded

- The progress map now records real-game and client picture comparisons with per-map results. Maps 102 and 103 are fully
  alike; the other look sections stay open until their pictures match.

## 2026-12-28: every recorded fight is the game's to the last bit

- All 152 fights recorded from the real game now run the same in the Rust version in every body, bullet and weapon to
  their last step: 40,780 steps with every weapon, the bosses' ones too.
- Fists no longer push a snake a third too hard, a hit on a snake shakes the camera, and a black hole pulls as in the
  game from its first step.

## 2026-12-28: walls of held blocks to the last bit

- What lies on the same held block, such as ice or a platform before it falls, is solved apart and only then counts as
  one group, and a held block counts as asleep when something leaves it. All recorded walls that break, get hit and fall
  asleep are now exact.

## 2026-12-28: bullets hit and live as in the game

- When two limbs are in a bullet's way, the hit now comes out as in the game to the last bit. The engine tests one shape
  after the other, and each hit shortens the way for the next, so the order had to be the engine's own.
- Every pellet of a gun with several goes away in time and opens into what it holds. Before, only the first one did.
- 147 of 152 recorded fights are exact to their last step.

## 2026-12-28: weapons join and leave the world in the game's order

- The engine solves in the order things came, so a weapon that came from the outside in changed the last digits of every
  player in the fight. Weapons now join from their innermost parts outwards, also with the pickup that the shield, the
  fan, the laser and the golden sword still hold inside. 138 of 152 recorded fights are exact to their last step.
- A shield that is picked up from the ground no longer leaves an invisible body behind.

## 2026-12-28: saw sparks, sound and shake

- The Halloween saw casts a ray from every tooth, emits a spark at each hit, shakes the camera, and eases its looping
  sound and low-pass filter as hits arrive.

## 2026-12-28: snakes, chains and glue to the last digit

- Bodies that touch, chains that are pulled apart, snakes that hatch and things stuck with glue now go through the
  engine in its own order: 136 of 152 recorded fights are exact to their last step.

## 2026-12-28: the server plays the game's own physics

- The server's flat stand-in engine is gone. Maps, crates, chains, ice, guns, snakes, shots and explosions run in the
  rebuilt PhysX with the game's own objects and scripts, and players are whole characters in it instead of capsules.
- A round starts as in the game: the map is loaded, hidden, slides in held and is let go, and nothing moves until the
  countdown ends. Recorded from the real game that way, 70 of the 120 maps are the same in every object at every step
  until the end of the recording. The others match until the map is let go; most then differ in their last digits.
- A dead player's body stays and gets in the way, as on a host's screen. A thrown weapon now lands in the same place for
  everyone.
- With four players a step takes 0.2 ms on average and 0.9 ms on the fullest map, of the 16.7 ms there are.

## 2026-12-28: projectile rotation in the client

- Needles and other projectiles keep the rotation stored by the game, including their roll, instead of being turned back
  upright from their direction.

## 2026-12-28: weapons change, run empty and come back as in the game

- The boss's weapons turn into the next one after a shot or some seconds, and the ring opens into its 72 bullets. A gun
  that is picked up again goes on where it was put away: the game keeps its burst, its speed and its place.
- An empty weapon falls out of the hand as a real body, a gun that breaks drops at once, a heavy weapon flies where the
  player points, and a weapon that lands shakes the camera.
- Fights with ice, shotguns, revolvers and rockets are now the game's to the last bit in every recording. Recorded
  fights are compared bullet by bullet and with every weapon that lies around: 125 of 152 are exact to their last step.

## 2026-12-28: a match on one computer

- `--local` starts a two-player match in the client with no separate server process: the server runs in the same
  process on a local port and two players share one keyboard and mouse. The first player uses A and D to run, W to
  jump, S to duck, the mouse to aim and punch, F to throw and its right button to block. The second player uses the
  arrow keys, Right Shift to punch, Right Control to throw and Right Alt to block, and aims in the direction they run.
- Both players see the same map, hits, deaths and the next map, as in an online match. The local lobby is covered by
  `two_players_join_a_local_lobby_on_one_computer`, and the two-player fight by the existing play test.

## 2026-12-28: local players join with their own devices

- Local play now joins like the original game: one keyboard-and-mouse player plus one player per gamepad, up to four,
  and each joins by pressing a button on its own device. Colours and joining order follow the game, and disconnecting a
  gamepad removes its player. The second keyboard set stays as a fallback for pressing the arrow keys when no gamepad is
  connected.

## 2026-12-28: editor maps can be read and opened

- The client reads the BinaryFormatter level files the editor saves, with bounded counts and clear errors for unknown
  data. Placed objects and weapons become map trees in file order, with the loader's transforms, spawn points and
  network ids, and `--custom FOLDER NAME` draws such a map in the client window. `--workshop FOLDER ITEM` opens a map
  from a Steam workshop content folder. Custom maps keep their folder or workshop identity instead of an invented level
  number, and objects with a vegetation seed grow their plants with the game's own random sequence. `--replay FILE`
  plays a recorded match back, and local matches record into the system temporary directory's `sf-client-replays`
  folder.

## 2026-12-27: the first piece of a client without Unity

Playable with fists so far ([#72](https://github.com/milescoviello/sf-multiplayer/issues/72)).

- `crates/client` opens every map of an installed copy of the game and draws it with the game's shaders, bloom and
  colour grading rebuilt. All 124 levels load and draw in 6 s.
- Lava bubbles, embers rise and snow falls: the game's particle systems run, with their own settings.
- It joins a lobby of a server, loads the maps that are played there and shows every player as a stick
  figure in their colour, drawn from the game's own lines. Each one is a real character: it walks, jumps, falls,
  punches, blocks and dies by the game's scripts, from what its player's own client reports. With 150 ms of delay and
  up to 70 ms of jitter it is about half a body height behind its original.
  Crates and breakable pieces move with the server. It takes a spectator seat for that, so the lobby needs one
  (`spectators` in the server's config).
- Standing, walking, ducking, jumping, wall jumps, punching, blocking, and picking up and firing most weapons are the same
  as in the game to the last bit, over whole recorded plays, also with two players who push each other. So are bullets
  that hit, grenades, the flamethrower, the fan and dying.
- Beams and other zones hurt and push in the same step as in the game.
- Limbs, crates and hulls that cross or sink deep into each other touch as in the game.
- Ice breaks as in the game: the same pieces come loose, fly the same way and leave the same wall standing. Timers,
  spawners, belts and fuses of the maps run too. On 99 of the 120 maps every object is in the same place as in the game,
  to the last bit, for ten seconds. The server does not use this map engine yet.
- Rockets, needles, the shield and the bouncing weapon are the same as in the game too, and nobody can stand on a snake.
- Miniguns and the Deagle are the same when they touch the ground, the bow bends, and pellets fly as in the game.
- The camera shakes as in the game to the last digit, also by explosions, needles, ghost bullets and the golden sword.
- `--play HOST:PORT LOBBY` plays in it, with keyboard and mouse: run, jump, duck, punch, block. The own character is
  calculated on this PC, and everyone gets its hits, pushes and death as from the game. Lava burns, spikes and the edge of
  the screen kill. A lobby starts in the game's waiting room, and rounds slow down, change the map and count down for as
  long as in the game.
- Weapons are real objects in a real hand: all 65 can be picked up, held, swung, fired and thrown (F), with the weight,
  recoil, cooldown, ammunition and slow turning of the game. Swung and thrown weapons hurt, a hard hit knocks a weapon
  out of the hand, and thrown ones bounce off walls. The server now also tells spectators which of a map's own weapons
  are left.
- Bullets fly with their glowing trails, shells and splashes, at the game's speed, spread and friction, bounce as often
  as in the game and stop at walls, crates and players. They hurt by body part, push, knock weapons out of hands, tip
  crates on the server, and a fresh block sends them back.
- Grenades, rockets, lava, flames, the time bubble, beams, planted swords and snakes work and are drawn with the game's
  own fire, smoke and rings. Explosions hurt every limb in reach and throw it as the game's engine does: grenades, the
  god pistol, the golden sword, the ice gun and the lava spray are alike with recordings of the game in all 300 steps.
  Snakes chase, pull and bite; online every client moves them itself and the server says whom they chase.
- Glue ties players to walls and to each other until it is pulled too hard, needles fly back out of the wall, planted
  lasers light up after a second, and black holes grow, pull everything in and kill. The glue and the planted laser are
  alike with recordings in all 300 steps. Only the boss's weapons are still missing.
- Muzzle flashes, laser sights, spinning barrels, shells, whips, the stream gun's beam with its molten end and the golden
  sword's glitter are drawn on the weapon in the hand, and jumps, landings, steps, punches, blocks and wounds raise the
  game's own dust, sparks and drops. The screen shakes as in the game: its camera hangs on the same springs, and a
  recording of it is followed to 0.00004 units.
- Rounds change as in the game: the winner is praised in their colour and wears the crown until someone kills them, the
  old map slides out and the next one in while everyone floats frozen to their next place, and "3 2 1 FIGHT" starts it.
  The texts use the game's own fonts and its rules for placing letters.
- Chat: Enter opens the typing field, and what is said hangs in a bubble over the head, sized and timed as in the game
  and passed through its own word filter. Bubbles and player names keep their world placement in multiplayer. The commands
  of the server work there too. "PLAYER 1" to "PLAYER 4" show over the heads when a map begins; names from Steam are not
  known to a client without Steam.
- Everything in a fight can be heard, each with the game's own choice of sounds, volume and pitch: jumps, landings, steps,
  punches, parries, blocks, deaths, shots and their hits, throwing, explosions, fire, snakes and moving chains. The sound
  groups are read from the game's mixer, and a black hole drowns out music and fight as it does there.
- The game's music plays: the six songs in shuffled order, and the four Halloween levels fade over to their own.
- `tools/picture-recorder` saves pictures of the same levels from the real game to compare with.
- Picture captures stay at the frozen first moment of each level, matching the real-game recorder.
- The title menu and other UI boards now face the camera. M toggles the menu, O shows the options screen, and Escape returns to the title.
- Options controls change and save volume, resolution, framerate, fullscreen, vsync, antialiasing and screen shake, using the game's own value lists and defaults.
- Keyboard, mouse and controller bindings match the game, including left-stick/D-pad movement, right-stick aim and the controller action buttons.
- `sf-client GAME_DATA --shot FILE [LEVEL]` renders one final map frame without a window, defaulting to level 1.
- `crates/client/examples/compare_pictures.rs` compares those pictures with the client's pictures pixel by pixel,
  reports exact and within-one channel counts for the progress map, and saves difference pictures.
- The README's map now also shows the client and the base for training bots.

## 2026-12-26: towards the game's exact physics

Not used by the server yet ([#51](https://github.com/milescoviello/sf-multiplayer/issues/51)).

- `crates/physics` is a port of the game's engine, PhysX 3.3.3. It gives the same bits as the real game in 126 recorded
  scenes: crates that fall, slide, land by the dozen, hit each other in the air and pile up, balls and capsules, broken
  pieces of any shape (their hulls are made from the points as the engine makes them), and joints: hinges, chains,
  drives, and the elbow, knee and wrist limits of the characters, at any angle. Bodies the game holds in its plane,
  which is nearly every crate and chain, are held the same way. Joints that stretch too far are pulled back, which keeps
  the limbs of a character together when it lands.
- Contacts and joints are solved in the game's own order, which decides the last digits in a pile. The engine's own
  mistakes are copied too: contacts that it solves four at a time never hold better than sliding ones, and keep an old
  grip after they have turned away from it. Constant forces, doors with springy limits and bodies that only scripts move
  work too.
- A thing made of several colliders, or one that lies on several pieces of ground, settles as in the game: everything
  between the same two bodies is solved together. Bodies fall asleep and wake each other in the same step as in the game.
- Bodies, colliders and joints can be added and removed while it runs, which breaking pieces and picked-up weapons need.
  What rested on a removed crate wakes up and falls as in the game; when a new crate takes the place of a removed one, a
  pile can still drift in the last digits.
- Whole maps load into it. Of the 69 maps with moving bodies, 59 match in every bit over 2 s: every castle door, all
  crate towers (Desert2 to Desert10, up to 162 crates that fall over each other), bridges and chains of up to 104 links
  (Castle17, Xmas7), guns that hover over the ground, and platforms that follow a path. The other 10 are a few chains and
  barrels, and scripts that still have to move over
  ([#56](https://github.com/milescoviello/sf-multiplayer/issues/56)).
- Piles that break up match too: groups of touching bodies get their numbers as in the game when a contact is lost.
- Unity's arithmetic for nested, scaled and mirrored objects is rebuilt: 2,985 bodies in the 120 maps start exactly where
  the game puts them, and mass, centre and inertia come out the same for boxes, balls and capsules of any size. A capsule
  takes its height from the object's y scale whichever way it points, as in the game. The falling platforms of two
  Christmas maps stand turned the wrong way on the server today; that ends when the maps move to the new engine.
- Bullets will hit as in the game: its thin and thick ray casts against boxes, balls and capsules give the same hit in
  all 2,880 recorded casts.
- Characters run in it with the game's scripts: they stand, walk, duck, jump off the ground and off walls, punch, kick,
  block, get hurt and die. With every step started from the recorded one, each limb is within 0.0004 of the real game over
  2,340 steps of standing, walking, ducking, jumping, punching, blocking and dying. Where two fighters touch in several
  places at once, the order of solving is still off. They hold no weapons yet
  ([#57](https://github.com/milescoviello/sf-multiplayer/issues/57)).
- `tools/character-recorder` plays scripted moves with real characters in the game and records every limb.
- `tools/physics-recorder` records scenes and maps in the real game, every body and contact after each step.
- The README opens with a map of the whole game: what matches it exactly, what runs, what is open.

## 2026-12-26: the server is one Rust program

It replaces the headless copy of the game with its plugins, the Go router, the Python lobby tools and eight systemd units
([#28](https://github.com/milescoviello/sf-multiplayer/issues/28)). Players keep the mod they have. Setting one up:
[`docs/DEPLOY.md`](docs/DEPLOY.md).

- It reads all 120 maps, 36 weapons and the physics settings from an installed copy of the game. Four empty lobbies take
  21 MB of memory and 1 % of a CPU core; before, each lobby was a whole game.
- Dropped and spawned guns have a server copy that every player follows. Shots, explosions and snakes act on the server's
  world.
- What works differently on purpose:
  - Someone who joins during a match loads the running map, as in the stock game, instead of waiting in the lobby.
  - A hit is checked against the player it hurts, and a third player can't report someone else's hit.
  - `/map` takes a map name (`/map Desert8`), `/weapons` takes weapon names, `/kick` takes a color.
  - Someone who hasn't joined can't use chat commands.
  - RESTART of a lobby that doesn't exist is refused, and CREATE answers once the lobby exists.

## November 2026: the open beta

| Date | Player plugin | Changed |
|---|---|---|
| 11-12 | 0.7.16 | The stock game leaked memory through its controller library, about 25 MB an hour. Fixed here and in a [plugin of its own](https://github.com/milescoviello/stick-fight-xinput-leak-fix). |
| 11-11 | 0.7.13 to 0.7.15 | A kill shows the moment it lands. Halloween's fading platforms agree for everyone. One countdown per round, started together. Creating a lobby works again. |
| 11-10 | 0.7.9 to 0.7.12 | Ice chunks, black holes and sinking pillars follow the server. COMP sides alternate. Map weapons can always be picked up. |
| 11-10 | 0.7.8 | Slow PCs switch post-processing off by themselves. Other players move smoothly on uneven connections. |
| 11-10 | 0.7.7 | The current 64-bit Steam build works. The installer picks the right mod loader. |
| 11-10 | 0.7.6 | COMP evens out ping: round start, weapon drops and contested pickups. |
| 11-10 | 0.7.5 | No game file is shipped any more: the online code is built in memory from the player's own copy. |
| 11-09 | 0.7.2 | One installer for Windows, one for Linux and Steam Deck, with automatic updates. Lobby list, session tokens, rejoining after a restart, crates that follow the server, COMP rules and replays. |

## May to July 2026: the first versions

A headless copy of the game as the server, world snapshots at 60 a second, crates decided by the server, several lobbies
behind one port, and the lobby list in the game.
