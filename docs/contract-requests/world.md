# Contract requests from `world`

None of these block anything; `world` works around each as described.

1. **No ledger event for readying a carried thing.** `Use` on a weapon or key in the pouch swaps it into the
   hand (§2.2). `truth::EventKind` has no variant for that, so the swap is the one hand action that changes
   `BodyTruth.held` / `pouch` without an event. Suggested: `EventKind::Readied { by: AgentId, item: ItemId, kind: ItemKind }`.
   Workaround: the change is silent in the ledger; everyone still sees it through `SeenAgent.hand`.

2. **No ledger event for a jump.** `Jump` changes `z` and spends stamina with nothing in the ledger.
   Suggested (only if telemetry wants to count them): `EventKind::Jumped { by: AgentId }`.
   Workaround: none needed for play; observers see `Doing::Airborne`.

3. **`Refusal::Occupied` is never produced.** A doorway that already holds someone simply does not hide a second
   body (`SelfSense.in_doorway` stays `None`); no verb in the table can fail for that reason. Either drop the
   variant or say which verb should return it.
