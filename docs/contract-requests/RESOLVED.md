# Decisions on the stage-1 requests

- **Names**: `agent_name` no longer maps ids 0 and 1 to the same name (it indexes by the id itself).
- **mind 1 (pouch slots)**: guaranteed and now documented on `SelfSense.pouch`: slot order, no holes.
- **mind 2 (standing still turns into rest)**: confirmed. Only `Action::Idle` counts toward rest in `world`.
- **mind 3 (who hit me from behind)**: confirmed. `world` leaves `Felt.by = None` unless the face was made out.
- **mind 4, 5**: no change.
- **cortex 1–3 (informant, rumour source name, reflect circumstances)**: deferred to stage 2; the workarounds stay.
- **world 1–2 (`Readied`, `Jumped` events)**: deferred; nothing reads them yet.
- **world 3 (`Refusal::Occupied`)**: the variant stays, unused.
