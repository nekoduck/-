# Requests and assumptions from `mind`

None of these block the mind crate; each is worked around as described. They are listed so `world` / `sim`
can either confirm the assumption or change the contract.

1. **`SelfSense.pouch` carries no slot numbers.** `Carry::Pouch(u8)` names a slot 0..=2, but the pouch is
   handed over as a `Vec<CarriedItem>`. The mind assumes the Vec index *is* the slot index. If the world keeps
   holes in the pouch this breaks `Use`/`Give`/`Drop` from the pouch. Request: `pouch: [Option<CarriedItem>; 3]`,
   or a documented guarantee that the Vec is in slot order with no holes.

2. **Standing still turns into rest.** Idle for `REST_AFTER` ticks settles a body into `Doing::Resting`, which
   cuts sight and hearing to 35%. A mind that is watching, waiting for an answer or holding a post must not go
   deaf by accident, so every 45 idle ticks it sends `Move { dx: facing * 0.05, dy: 0, run: false }` (a turn in
   place, no step). The mind assumes this breaks the idle streak. Request: confirm, or say what does.

3. **Who hit me from behind.** The mind takes the identity of a blow on its own body from `Felt.by` only and
   ignores `Witnessed::Hit { on: me, by }`. If the world wants a blow from behind to stay anonymous it must
   leave `Felt.by = None` (as documented); nothing else is needed.

4. **Own utterance ids are unknown to the speaker.** A mind does not learn the id the world gave its own
   speech, so answers (`Accept { re }` / `Refuse { re }`) are matched to what it asked by sender and recency,
   not by `re`. No change needed unless the world echoes a speaker's own `Heard`.

5. **`SeenFixture.pos` and `SelfSense.pos` are taken as exact** when judging grab reach (the mind stops
   `GRAB_REACH - 3` from a fixture and then grabs; on `Refusal::OutOfReach` it steps 6 closer and retries).
