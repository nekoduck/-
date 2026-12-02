# Art notes

All art under `assets/quiver/` is from Quiver's beat-em-up template (CC BY 4.0, see `assets/quiver/README.md`),
downscaled to 50%. Only images were taken; no code. There is no audio and no item, weapon or icon art:
those are drawn in code.

Sprites face right. Frame sizes differ between animations of the same character, so anchor every frame at
bottom-centre (feet) and scale per body so that standing height on a 720-line screen is roughly:
Light 125 px, Medium 140 px, Heavy 160 px.

## Bodies → sprite sets

| Body | Set | Path under `assets/quiver/characters/` |
|---|---|---|
| Light (also the player) | Chad | `playable/chad/resources/sprites/` |
| Medium | Sargent | `enemies/sargent/resources/sprites/` |
| Heavy | Tax Man | `enemies/tax_man/resources/sprites/` |

NPCs are told apart by hue-shifted recolours (the player keeps the original colours and a ground ring).

## Frame use (decided from contact sheets)

**Chad (Light)**: `idle/` 4 frames (fists up: use as *squared up*); `walk/` 12; `punches/` punch1_00–01 and
punch2_00–01 = light strike (alternate), punch3_00–04 = heavy (crouch then uppercut; punch3_00 is a crouch and
doubles as *bend*); `jump/` jump_01–04; `air_attack/` 2; `hurt/` hurt_high, hurt_mid; `knock_out/` 6 (last = lying);
`turn_around/` 3 (the middle frame faces the camera with arms down: use as *at ease*).

**Sargent (Medium)**: `idle/` 4; `walk/` 12; `attacks/punch_1/` 4 = light; `attacks/punch_2/` 9 = heavy;
`attacks/punch_3/` is a dash with baked trails: skip; `jump/` jump_01–08 (02 is a low crouch: *bend*; 04 knee: air strike);
`hurt/` 2; `knockout/` 6 (last = lying); `turn_around/` 3.

**Tax Man (Heavy)**: `idle/` 8; `walk/` 16; `attacks/slap/` 4 = light; `attacks/combo_sequence/` attack_00–14 = heavy
(ignore the `_blur` variants); `hurt/` 2; `knockout/` 2 (kneeling only: kneel = down, rotated + desaturated = dead);
`seated/` laughing 4, wine_drink 2, wine_swirl 2, engage 3 (use for *rest*); `turn/` 3. No jump frames (heavy bodies cannot jump).

Nobody has guard, bend, eat, give, talk, run or weapon-in-hand frames. Make them in code so that each is plainly
different from idle: guard = slight squash + a forearm arc + rim colour; bend = tilt forward about 35° and lower;
eat / give = at-ease frame with the item icon moving; run = walk cycle at 1.6× with a lean and dust;
hurt posture = hunched tilt and slower walk; staggering = sway; weapon = an icon at the hip, and a coloured swing
arc as long as the true reach while the strike is active.

## Stage

`assets/quiver/stages/stage_01/stage_elements/`: `skyboxes/`, `buildings/` (about 300–900 px wide, 400–780 tall),
`sidewalk/`, `pavement/`, `fence/`, `gates/` (use for the east gate), `street_poles/`, `decorations/`,
`vending_machines/` (140×170). Compose a 5600-wide street from these by tiling; doorways are dark openings drawn
in code over building fronts; dumpsters, lockboxes and the clinic box are drawn in code.
