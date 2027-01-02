# AGENTS.md: the bots

For all work on the bots: `crates/trainer`, and `bots.rs` in `crates/client`. The [rules of the repository](../../AGENTS.md)
hold here too. Commands and settings are under "Training bots" in [DEVELOPMENT.md](../../docs/DEVELOPMENT.md).

**The goal:** a bot that beats the best players, on every map, with every setting of a match, at every frame rate.

## How to change a bot

1. **Watch it first.** Say what goes wrong in the game, not in a number.
2. **Measure that one thing:** how often, how long, at what distance, with what in its hands. A guess about the cause is
   wrong more often than right.
3. **Change one thing,** and measure the same thing again, against the version before.
4. **Commit it alone,** with both numbers. What brings nothing goes out again.

## What a score is worth

- **Score a bot where it plays.** `sf-train compare` does not go through the window. The example `bot_against_me` does. A bot
  that won nine of ten fights in the trainer lost every round in the window, because it moved the wrong fighter there.
- **`sparring` never changes,** mistakes included. It is the yardstick for old and new bots. What works better goes into
  `instinct.rs`; a new kind of opponent goes into `rivals.rs`.
- **Look at both fighters, not only at who wins:** shots, hits, damage, weapons, falls. Rivals that stood still for a whole
  training lost as well, and nobody noticed from the wins.
- **Look at the worst maps,** which `sf-train compare` names. A bot that won 81 % of its fights won 9 % on one map, where it ran
  into a laser in 74 %. Nothing else showed it.
- **Count enough fights.** 1,000 fights are off by up to 3 points, 100 by up to 10. A change that won 71.0 instead of 68.0 % of 3,000
  fights was worth half of that in 12,000.
- **Look at fights of three and four as well.** Rules that knew only the nearest enemy left a bot without a guard against the
  one who shot at it from behind another.
- **Play with the numbers of a real player.** The rounds written down said 66 to 518 frames a second, 361 in the middle, while the
  futures stopped at 120 and every test ran at 240.
- **People decide.** Every fight a player joins is written to `FOLDER/fights`. How a person wins is worth more than any score
  against a scripted fighter.
- **Ask the recorded fights what a person does,** before a bot assumes it. 22,705 moments of 76 fights: a person stands in 43 % of them,
  goes where the instinct would in 31 %, and presses the button for a punch in 4.5 % of all decisions. After 0.27 s they are 0.9
  away from where they would have gone on to, and 2.3 from where the instinct would have gone. So in every second future people go
  on as they do (`Choice::of_somebody_who_goes_on`), and bots follow the instinct.
- **Test several frame rates,** from 20 to 1,000 and uneven ones. There is no usual one.
- **A decision has 33 ms.** One that comes later is lost, and the bot falls back on what the network does without thinking. It
  begins as late as it can, so that it plans from what really happens and not from a guess.
- **Compare each way around the real one with the real one.** `late:12` lost 22 to 77 against `think`, which was far too much for 12 ms:
  skipping to the decision had used up its clock, so the move that was judged lasted one frame instead of eight.
- **Count the answers that come in time, at several frame rates.** At 60 frames a second none of 600 did, because one late answer
  held back all that followed. The wins did not show it.
- **Count them on the heaviest maps as well.** A plan takes 6 ms on most maps, with eight threads, and 38 to 59 on maps 11, 12, 87
  and 89, where hundreds of things lie. In two fights of three 99.8 % came in time, and on these maps 18 to 56 %. So a plan ends
  at its deadline: every idea gets its first try before any gets its second, and the best so far counts. Now 98 to 99.5 %.
  Build a window for players with full optimization: without it 11 % of the decisions came too late with two fighters, 45 %
  with three.

## What a training teaches

- **It learns what is paid, and nothing else.** Charged only for shots that missed, bots stopped shooting and threw every
  weapon away. After each change in `[reward]`, look at the habits as well as the wins.
- **What the network gets wrong again and again can be a rule** in `usual_shares`, such as `trigger` and `may_throw`. A rule
  needs a measurement, and one that is too strict costs as much as none.
- **The network jumps around its strength,** so the mean of the last rounds is saved.
- **Mover and judge are two networks.** As one, every lesson for the moves disturbed what it knew about positions. Three hours after
  they were split, the judge says better who wins: a correlation of 0.29 instead of 0.27, from both sides 0.30 instead of 0.29.
- **Bots learn only from opponents that punish a mistake.** Against copies of itself a bot never learns to survive a gun.
- A bot uses what a player can see or work out. The random numbers of the game stay unknown to it.

## How fights work

Read in the game's code and measured. Lengths are in units of the game.

**Moving**
- A punch carries the body in its direction. Along a run, one every 0.3 s: 19 instead of 12.6 in 1.5 s.
- Upward, together with a jump: 5.2 high, a plain jump 2.9. At the ground: 1.4.
- **The highest jump: punches and a block straight up, begun in the same decision as the jump. 6.9 high.** A block pulls the
  hands to the aim with a force of 50,000, nothing pushes back, and the body comes along. Begun one decision later: 5.3.
  While running it goes as far as punches along the run, and falls into fewer pits. The instinct wins 67.4 instead of 64.0 % with it.
- Up and ahead: 4.2 high and 11.4 far, a plain running jump 2.4 and 8.7.
- A jump off a wall works again and again, so walls can be climbed. A jump still works 0.2 s after leaving the ground.

- A laser stops no ray, and one that sweeps is no body with a speed: `Solid::velocity_at` knows it from where it was before.
- **The network may not run into a danger** (`ways_that_hurt` in `dodge.rs`, `Urge::hurts_across`): a direction that meets one within
  0.65 s, with and without a jump, has no share as long as another one is safe. Half of all losses of a trained bot were deaths
  without an enemy, and in many of them the instinct had stopped and the network ran on. Five maps with lasers, 1,194 fights: 91.2
  instead of 86.9 % won. The bot that thinks ahead on map 65, where one sweeps through the room, 76 fights: 96 instead of 83 %.
  Only beams and what moves count. With spikes that stand still, which the rays show, both bots stood on their ledges of map 117
  until the time was up: 45 instead of 13 of 90 fights never ended.
- **A rule has to be tested with the same bot on both sides, on all maps.** Two rules (no shots at ice, no way into spikes) won more
  against `sparring`, which comes to the bot, and made two equal bots stand still forever.
- The two lasers of map 66 are on for two seconds and off for one, the only ones on any map that pause. A bot went through when they
  were off and burnt in every third fight. Now one that was ever on counts as on, and it wins 97 instead of 62 % there. Knowing the
  rhythm and going through at the right moment won 84 to 89 %.
- **`dodge.rs` looks 0.65 s ahead** whether a run, a stand or a jump meets a danger, and takes the way that meets none. On the three
  worst maps (62, 66, 120) the instinct wins 59.0 instead of 44.5 %, on all maps 70.8 instead of 69.3 %. It must not let go in the
  middle of a leap over a pit of spikes: that lost 91 of 107 fights on map 29, which only the list of the worst maps showed.

**Fists and blocks**
- A punch does 22.5, one every 0.3 s.
- Only the first 0.3 s of a block count. A punch in that time throws the attacker back and stops them for 1.5 s; a bullet
  flies on along the aim of the block. Blocks need empty hands and can follow each other after 0.3 s.
- A block covers 40 degrees around the aim, times its power. It loses half of that in a second and 0.3 each time it is let go,
  down to 0.3: after two blocks in a row 12 degrees are left. Without a block 0.3 come back in a second.
- **What counts is the direction of the attacker's aim or of the bullet,** in the frame in which the fist arrives, and never where the
  enemy stands. Whoever punches upward for a higher jump still hits, and a bot turns its aim while the fist is on its way. So a
  block is aimed anew in every frame (`guard` in `aim.rs`). Of the punches at somebody who blocks 218 instead of 113 were turned
  back in 100 fights of two trained bots, and 51 instead of 212 hit in full.
- **A punch whose aim jumps from one side of the block to the other cannot be blocked** (`around_the_block` in `aim.rs`). The fist
  is pushed along the aim of each frame, so what goes aside cancels out and it still flies straight. The swing has to go around
  the block the enemy really holds, which wins 74.1 % of 2,000 fights against the same bot without either; one around the own aim
  67.9. A punch has few frames at low rates, where the swing is worth less: against the same bot without it 54 % at 30
  frames a second, 58 at 60, 63 at 144, 73 at 240 and 67 at 360.
- **A block waits rested until something comes** (`against_what_comes` in `aim.rs`). In sight of a gun it used to be pressed again and
  again, and covered 12 degrees instead of 40. Now the choice to block means to be on guard: the button goes down in the frame
  after a shot or a punch began, and stays down for its 0.3 s, because the next one can begin only then. Bare hands against a
  marksman, 4,800 fights: 10.2 instead of 11.9 % lost for a trained bot, 13.4 instead of 16.6 for the instinct, a third less
  health a second. It also points at the bullet and not at the shooter. Let go as soon as the first bullet was past, 72 % of
  the damage came from the next ones. Grenades and sprays still get through.
- Only bots do these, and the waiting punch below, in every frame (`Aims::has_reflexes`). `sparring`, `rivals` and people in the
  futures do not.
- **A frame handles the punch before the block.** Pressed together, both begin: the punch goes out from behind a fresh block. Worth
  it when a punch is coming, 64 instead of 60.5 %. With every punch it wears the block out, 54 %.
- **Whoever punched first cannot be hurt for 0.3 s by a punch that began later.** The later one is thrown back. So in a brawl
  punches follow each other without a pause. And a punch right after one of the enemy is wasted, which was every eighth one up
  close: 3 to 18 % of those landed, of the others 40 to 85 %. The button waits by itself until the enemy's punch is 0.25 s old
  (`a_punch_would_bounce_off` in `aim.rs`): 2,241 to 1,741 against the same bot without, 2,104 to 1,884 at 144 frames a second, no
  difference at 60. At 0.22 s it is worth half of that. At 0.27 it loses, because the enemy can press again 0.26 s after its punch
  came out: a punch comes out 0.04 s after the button. A block instead, for the punch that could come next, wins only 70.3 %: most
  of the time none comes.
- **Whoever was blocked is helpless for 1.5 s:** no punch, no block. So is whoever lies on the ground. Going for them at once when
  the way takes no longer than that (`within_reach_while_helpless`), and for no weapon, wins 74.0 instead of 70.5 % of 9,000 fights.
  **Running away while helpless oneself** wins 76.9 instead of 73.4 %, but not over pits (74.7 %).
- A punch does the same damage everywhere on a body. It pushes further the less health is left.
- **The button stays pressed for the whole decision,** and the instinct counts what gets ready within it. 0.3 s are nine decisions
  to the millisecond: whoever asks at the ninth whether a punch is ready hears no and waits for the tenth. 69.3 instead of 67.7 %
  of 12,000 fights won, a trained bot 81.2 instead of 79.1 %.
- In the air, and for 0.4 s after a jump, a punch is a kick: the same damage, twice the force on the own body.
- A punch that hits starts the count for the next one at 0.1 s instead of 0, and whoever hits in the air can jump once more.

**Weapons**
- The first one drops 2 to 4 s into a round, then one every 5 to 8 s, from 11 high, 0 to 8 beside the middle. **The sides
  take turns.** Whoever is high up on the right side is there first.
- It is taken when something begins to touch it, a hand included. It is locked for its first second.
- **A weapon is taken with a full magazine,** whatever was left in it, and it is gone after its last bullet. Thrown at the own feet
  it is back after 0.8 s in half of all cases.
- Whoever holds a gun can neither block nor punch. Up close it is thrown: that hits hard and knocks down.
- **Every weapon has a health of 1:** the first punch or bullet that hits it knocks it out of the hand.
- **A thrown weapon does 55 damage, no block stops it, and at high frame rates it is mostly harmless.** The throw gets its speed in
  the next of 50 physics steps a second, and the first frame that finds it slower than 10 takes its damage away. Against somebody
  who stands still 4 to 6 away, 45 % of throws hurt at 30 to 60 frames a second, 27 at 144 and 8 at 240 to 400. Let go in the frame
  before a step (`a_step_comes_after_the_next_frame` in `actions.rs`) 40 % hurt at 400 too. It also flies along the aim of the frame
  before, at 35. Fights that begin with a gun: 84 instead of 76 % won. All fights at 360: the instinct 81.2 instead of 79.1 %, a
  trained bot 87.0 instead of 84.5 %. Whoever sees one come gets out of its way: 40.4 instead of 36.3 % with bare hands against a gun.
- Shots to the head count double, to the neck one and a half times. Bullets leave along the barrel, which follows the aim late.
- **A bullet begins at the tip of the barrel and never hits a wall from inside.** With the tip in a wall it flies through.
- **A free line to the enemy says nothing about the barrel.** 9 degrees off, or ahead of somebody who falls, it points at the floor,
  and 40 % of the shots ended there. The trigger looks along the barrel as well (`barrel_reaches`): 27 instead of 20 % of the shots
  hit, with a fifth fewer bullets and as many hits. 14,400 fights each that begin with a gun: 4.3 instead of 4.7 % and 2.8 instead
  of 3.3 % lost.
- **Shots come back from somebody who blocks as a bot does.** 510 of 20,000 fights between two equal bots ended with a death by an own
  shot, 160 of them with the M16. Fights that begin with one of eight guns, against the same bot with bare hands, in which each
  decides by what it knows (`shots_come_back_to` in `sight.rs`: hurt by more own shots than have hit bare hands):

  | The other one | Always fires | Waits until it cannot block | Waits once shots came back |
  |---|---|---|---|
  | Blocks like a bot | 47.2 % won | 52.6 % | 51.9 % |
  | Never blocks | 82.6 % | 66.9 % | 82.4 % |

  In 41 s of bare hands against a gun a person faced it 88 % of the time and covered it with a fresh block 21 %. The M16 is thrown
  like other guns once its shots came back: 50 instead of 37 % won, and still 95 % against who never blocks. After 7 seconds without
  a wound it fires again, or both would wait: on map 65, where a wall keeps two apart, 25 instead of 32 of 227 fights never end.
  Without the rule it is 8, and somebody dies without an enemy in 47 instead of 30.
- **Ice and crates stop the bullet that breaks them.** Every sixth bullet went at somebody behind one, and 1 to 3 % of those hit.
  Without such shots fights that begin with a gun, on the maps that have such pieces, 7,200 each: 4.0 instead of 7.2 % lost
  against a marksman, 6.2 instead of 8.2 % against `sparring`, for the instinct 8.8 instead of 13.8 and 10.1 instead of 12.1 %.
  **But ice can keep two apart for good.** Without any such shot 37 instead of 8 of 282 fights on map 115 never ended, and 11 of 43
  between two that think ahead. So a gun breaks the ice after 7 seconds in which nobody was hurt: 7 of 282, and with a gun 6.2 and
  3.4 % lost. After 2 or 4 seconds it is lost a little more often.
- **Count the fights that nobody wins** (`undecided` in `sf-train compare`), and map by map. Against `sparring` nothing showed.

- **A gun that kicks moves its owner** (`kicks` in `weapons.rs`). In 1.5 s, with one shot of a shotgun or the sawed-off:

| | Up | Across |
|---|---|---|
| Jump or run | 2.8 | 11 |
| Shots at the floor, or away from where it goes | 12.3 | 20 |
| Military shotgun (4 shots), minigun (21) | 13 to 17 | 20 |

- **A swing carries its owner as well** (`swings_carry` in `weapons.rs`). In 1.5 s, with one swing after the other:

| | Up | Across |
|---|---|---|
| Jump or run | 2.7 | 11 |
| Spear | 4.0 | 14 |
| Sword, whip | 5 | 19 |
| Laser sword, without a jump | 11.3 | 22 |
| Blink dagger | 33 | 31 |

  Fights that begin with one of the first four, 800 each for the instinct: 32.5 instead of 35.8 % lost. With the blink dagger it jumps
  into pits: 57 instead of 62 % won.

- **Most weapons are worth no more than fists.** The best bot wins 81.5 % with bare hands at the start, and 79 % with the average
  weapon. Clearly better: stream 95 %, M16 89, blink dagger 87, AK 84. Clearly worse: time bubble 60 %, laser (28) 64. Against
  somebody who charges in, a gun lasts two seconds.

**What wins in each case**, over 2,400 fights each against the same scripted fighter:

| Case | What to do | Won |
|---|---|---|
| Bare hands, the enemy has a gun | One block after the other in its sight, punch within 3 | 58 %, running at it 41 % |
| A gun, the enemy within 8 | Throw it, also from very near | 84 %, 76 % with throws that do nothing |

The M16 is the one that does more in the hand, 95 instead of 91 %, against who does not block its shots. Since throws hurt at every
frame rate no other gun does.

With a gun and the enemy far away, keep away and fire each time the barrel points at it, and only then: 55 % of the shots hit
instead of 26 %. With no weapon there yet, wait high up where the next one falls.

**Thinking ahead**, each against the same bot without that one thing:

| What | Won : lost |
|---|---|
| A block that is aimed anew in every frame, at the aim of the attacker | 192 : 45 |
| Three whole plans beside the single moves | 92 : 25 |
| Six plans instead of three | 63 : 37 |
| Others that follow the instinct in every second try | 60 : 36 |
| From what happens now instead of a guess of the next decision, 33 ms ahead | 86 : 34 |
| The same, but 12 ms ahead, as in the window | 44 : 55 |
| Futures at the 240 frames a second of the game instead of 120, for 8 % more time | 77 : 42 |
| In a game at 400, futures at 400 instead of 240, for 12 % more time | 67 : 47 |
| Four ideas of its own for 8 decisions instead of eight for 12, in half the time | 80 : 66 |
| Runs while it cannot punch or block, and no punch into one that came first | 136 : 60 |
| The highest jump, punches and a block straight up with it | 145 : 93 |
| Throws that wait for a step of the physics, and dodging them, at 360 frames a second | 125 : 73 |
| Punches and shots as soon as they can begin | 130 : 109 |
| The end of a future judged from both sides, two duels | 252 : 218 |
| The judge after three hours of its own instead of the one before | 126 : 113 |
| Getting out of the way of dangers | 126 : 108 |
| Plans that ride the recoil, with such a gun at the start, 240 fights each | 94.6 % won instead of 90.0, 1.2 falls instead of 4.2 |

A better rule of the instinct is also a better plan and a better picture of the others. How much that is worth to the bot that thinks
ahead shows only in a duel: coming for the helpless 116 : 120, running while helpless and waiting with the punch 136 : 60.

## Tried, and it brought nothing

- A second round of tries for the best ideas when thinking ahead: twice the time, the same wins.
- Futures at 60 frames a second in a game that runs at 240: 67 % instead of 78 %. Frames are cheap, because the physics has steps of
  its own, and for the same reason a training does not get faster without the fights at 1,000 frames a second.
- Changing its mind in the middle of a decision: 44 to 54, and 50 to 50 or 44 to 55 when the other idea had to be clearly better. It
  broke off half of its blocks. Some credit for the plan it follows already: 363 to 323 in all, in
  fights with three sizes of it, and none of them clearly ahead.
- Against a marksman who begins with a gun, 4,800 fights each of the instinct with bare hands: blocks only when a bullet or the barrel
  comes at it 74.0 %, high jumps all the way 74.4, both 74.4, keeping away until a weapon falls 72.1, against 75.1 %.
- Twelve decisions ahead instead of eight, with own futures that go on by the instinct: 66 to 90.
- Throws at the neck or the head, where 55 counts one and a half times or double: 82.1 and 81.4 %, at the hip 84.1. From within 5, 10
  or 13 instead of 8: 84, 83 and 82 %.
- After a throw, taking the weapon again with the enemy near: within 2.5 81.7 %, within 4 82.9, against 82.9 % of 9,000 fights.
  Getting out of the way of grenades, rockets and bubbles as well: 39.0 to 39.7 %, against 39.8 with bare hands against such a gun.
- A judge that learned from the results of 66,000 recorded fights: it said better who wins (0.33 instead of 0.30) and chose worse moves,
  94 to 143. One result says little about one position, so it was wrong by 0.07 at each, and a move changes less than that. Learned
  from what came within two seconds it was wrong by half as much, and won 122 to 113. **Knowing who wins is not knowing what to
  do:** a judge has to be steady from one position to the next.
- Own futures that go on by the instinct in every second try instead of by the network: 115 to 121.
- More of the instinct in the first choices of a trained network (0.72 to 0.94 instead of 0.6): 83.9 to 84.5 %, like before.
- A network of 512 x 512 instead of 256 x 256, widened so that it played the same at first: 50.0 to 49.5 % after 2.5 hours.
- An extra taste for weapons when thinking ahead, and an aim that never leaves the enemy: no difference.
- Learning from what thinking ahead finds: three quarters of the time, no stronger than the same time without it.
- Against a gun, decided 30 times a second: a block toward the barrel instead of the aim, toward the bullet in flight, let go for
  one frame instead of a decision, or never let go too early. 66 to 68 % each, like without. In every frame it does help.
- Thinking ahead for 0.4 s instead of 0.27 with exact futures: 56 to 64. Before that, 0.6 or 0.27 s instead of 0.4, four
  tries instead of two, or drawing its own moves more decisively: 47 to 51 of 100 fights each.
- Throwing a gun at the own feet instead of firing its last bullet, to take it again with a full magazine: 48.5 instead of 48.9 %.
  Bots seldom empty one.
- Plans in two parts, like away first and then at the enemy: 47 of 100. Three more plans, for a weapon at any price, up and away,
  and standing still: 61 to 55.
- Fixed rules for the recoil, a shot downward over every pit and none that kicks into one: 73.7 to 74.2 % in 3,000 fights each.
- Learning from thinking ahead once more, now with whole plans: after a quarter of an hour 46 to 53.5 % against the training
  without it, and falling.
- Copying a person, now from 23,000 decisions instead of 4,700: 8 % against a trained bot, 21 % against the scripted one. The copy
  learns when a person blocks, and nothing about where they go next that going on as before does not say as well.
- Shooting at the weapon in the enemy's hand instead of the body: the same wins, as many weapons lost.
- Aiming shots at the chest, the neck or the head instead of the hip: 70 to 71 % each.

- Ways that know the highest jump (HIGHEST_JUMP of 9 to 12 cells instead of 8) 66.1 to 68.1 %, lower ones for who holds a weapon (4 to
  6) 67.0 to 67.9 %, against 67.8 %, in 3,000 fights each.
- The stick down: ducking from a gun with a weapon in the hand 66.6 %, between two punches 66.3 %, falling faster onto what is below
  62.9 %, against 67.8 %.
- An aim worked out anew in every frame instead of every decision, for punches and shots: 68.5 to 68.2 %, and 82.6 to 81.9 for a
  trained bot, 4,000 fights each. For a block it is worth more than anything else. Jumps pressed in every frame: three points fewer.
- One sequence of buttons for the highest jump, searched on 48 maps at four frame rates: 7.1 instead of 6.5 on other maps, too little
  for 24 decisions by heart. A punch before the jump: 6.6.
- Keeping 8 away in a fight of three as long as two others live: 14.6 instead of 30.8 % won, a third of the deaths in pits.
- Jumping again after a hit in the air 65.3 %, attacks up close out of a jump 66.6 %, rising at who stands above 67.3 %, against 67.1 %
  without, in 3,000 fights each.

- Finishing an enemy who has one hit left before anything else: 71.4 to 74.0 %. Never fetching a weapon: 72.6. Keeping away with one
  hit left: 73.8. Punching from 2.2, 3.1 or 3.7 away instead of 2.6: 74.1, 73.8 and 72.2.
- Less lead for shots, 0.3 to 0.8 of it, because bullets pass in front of a moving enemy: 21 to 22 % of the shots hit either way.
- Blocking whatever comes, also when the bot chose something else: 48.8 to 50.9 %. Waiting with a punch until a closing enemy is
  within 1.7: 48.2 to 51.5 %. Punching one frame before the enemy can press again, instead of 0.25 s after its punch: 45.8 to 53.7 %.
- Running at a gun between two of its shots: 76.6 to 76.9 %.
- No shot that can be blocked with so little health that it would kill its owner: 1,986 to 1,995 against the same bot without.
- Going closer instead of keeping away once the shots came back: 51.0 to 51.9 %.
- Calm feet on loose ground while no enemy is near. Bots that run about on a tower of crates wreck it, but who stands still is hit:
  425 to 294 on map 38, and 344 to 428 on map 75.
- A barrel that has to point closer at the enemy before it fires (4 or 6 degrees instead of 9), or may point further off (13): 74.4 to
  74.9 % over 22 guns, against 75.2 %.
- Punches around the angle a fresh block covers, or none until it is old: 72.8 to 73.8 %, against 74.0 %.

## Finding a new trick

**Read the condition in the game's code, and count how often it fails.** Half of all damage between two trained bots came from
punches at somebody who was blocking. The code compares two directions, a log of both said 108 degrees apart in the middle, and
the rest was two rules of ten lines. They were worth more than everything before.

**Ask what each fighter can do right now.** Most of what made the instinct better is a state of one of the two that it did not look
at: who can punch, who can block, who is over a pit. Each is a rule of two lines, and 9,000 fights say in minutes what it is worth.

Let a search find it. Change a sequence of buttons for 1.5 seconds at random, keep what goes higher, and look which button it cannot
do without. 2,000 tries on each of 24 maps take two minutes, and showed the block in the jump, which nobody had looked for. Then
measure that one thing alone, on a hundred maps and at several frame rates.

## Where things are

| File | What it decides |
|---|---|
| `instinct.rs`, `dodge.rs` | What a bot does before it has learned anything, and the rules it cannot break |
| `foresight.rs`, `thinker.rs` | Thinking ahead, and doing it in time |
| `weapons.rs` | What a weapon is worth, and which ones kick |
| `sight.rs`, `view.rs`, `routes.rs`, `paths.rs` | What it sees, and the ways it knows |
| `arena.rs`, `rules.rs`, `starts.rs` | The fights of a training, their rewards, settings, frame rates, and how often each map comes |
| `sparring.rs`, `rivals.rs`, `league.rs` | Its opponents |
| `learner.rs`, `rollout.rs`, `training.rs` | The learning |
| `diary.rs` | Fights against people, written down |
