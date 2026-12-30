# Gray Haven: how it plays

There is no original game to measure. Every value here was chosen for this game ("designed", so marked estimated in mechanics.json) and is the value used in src/game.rs, src/levels.rs and src/terminal.rs.
Distances are in pixels: one text column wide, half a text row tall. The screen shows 80 x 44 of them.

## Movement
| Value | Setting |
|---|---|
| Walk speed | 17 px/s, no run, full control in the air |
| Jump speed / gravity / fall limit | 48 px/s / 90 px/s2 / 60 px/s (about 12 px high, 17 px far) |
| Steps climbed without jumping | 2 px |
| Kneel | stops you; 8 px tall instead of 12 |
| Shove when bitten | 5 px |

## Weapons
| | Pistol | Shotgun | Silver rifle |
|---|---|---|---|
| Damage | 10 | 45 up to 12 px, falling to 12 at 30 px | 40, double against wolves |
| Between shots | 0.28 s | 0.8 s | 0.9 s |
| Magazine | 8 | 5 | 4 |
| Reload | 1.0 s | 1.5 s | 1.7 s |
| Spare rounds | endless | 25 at most | 16 at most |
| Range | 60 px | 30 px | 78 px |
| Goes through | nothing | one body | every body |
| Found | from the start | road 2 | road 4 |

Shots travel 150 px/s, 8 px above the ground standing and 4 px kneeling. An empty magazine reloads itself.

## Monsters
| | Hit points | Bite | Points | Behaviour |
|---|---|---|---|---|
| Zombie | 30 | 10 | 100 | lurches at 6.5 px/s, leans back 0.45 s, swings. Some climb out of the ground (1 s) when you are 24 px away |
| Ghoul | 20 | 10 | 150 | crawls at 12 px/s, hops from 11 px; 5 px tall, so kneel |
| Werewolf | 60 | 18 | 300 | prowls at 17 px/s, crouches 0.5 s, leaps at 38 px/s, rests 0.85 s |
| Bat | 10 | 6 | 75 | circles 19 px up, swoops for 1.5 s |
| Pale lady | 40 | 15 | 250 | drifts at 8 px/s; can't be hurt while faded (1.5 s, 10 px/s); lightning makes her solid and still for 2.2 s |
| The Alpha | 600 | 22 | 5000 | last road only; leaps, gets faster, calls help at two thirds and one third |

They notice you at 56 px (the Alpha at 50).

## Health, lives, scoring
Health 100. After a bite nothing hurts you for 1 s. Pits cost 25 health and put you back on the edge. Medkit +40, shells +8, silver +6. Three lives, one more every 10,000 points, five at most. Losing a life restarts the road as you entered it.
A safe room gives 1000 points, 5 for each point of health, and 10 for each second under par (road length / 17 x 2.6). It restores health, fills the pistol, adds 6 shells and 4 silver rounds, and keeps your place.
When the last life goes, the score is posted and you can go on from the last safe room with the score at zero.
The board's own list keeps the best 15 games. With InterBBS on, each caller's single best score also goes to the hub, which lists the top 200 across all boards; a lower score never replaces a higher one.

## Storm
Lightning every 4 to 14 s depending on the road: two white flashes (0.10 s and 0.12 s) and an afterglow until 0.62 s. Thunder 0.3 to 1.2 s later with a small shake. Options > Lightning > SOFT removes the white flashes and the shake.

## Controls
Left/Right or A/D walk, Up or W jump, Down or S kneel, Space fire, 1 2 3 or Tab weapon, R reload, P or Esc pause, M sound. Number pad 4 6 8 5 also work.
Terminals that don't report key releases: a direction lasts 0.50 s, then 0.22 s for each repeat; firing or jumping keeps you walking or kneeling 0.45 s more.

## For the caller
Game steps 30 a second, pictures 15 a second, never more than 3 unanswered. Closes after 300 s without a key (warning at 270 s) or when the BBS time runs out.
