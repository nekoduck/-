# Contract requests from `cortex`

None of these block anything; `cortex` works around each as described.

1. **A plan job cannot say who the planner heard a habit from.** §3.7 wants the line spoken as a plan
   closes to name the habit *and the informant*. `DeliberationJob::Plan` carries the dossier as free prose only.
   Suggested: `informant: Option<String>` on `Plan` (the name the planner uses for whoever told them the
   strongest pattern), or `patterns: Vec<(Pattern, f32, Option<String>)>`.
   Workaround: the stand-in planner reads the dossier for a line of the form `听<名字>说…` /
   `heard from <Name> …` / `<roster name> says|said|told …`; the model is told to name the informant
   "if the dossier names one". With today's `mind::plan_job` no dossier line has that form, so no line names one.

2. **A rumour-wording job cannot name its source.** `Rumor.said_to_come_from` is an `AgentId`; the job has no
   name for it. Suggested: `source_known_as: Option<String>` beside `subject_known_as`.
   Workaround: the wording says "somebody told me" / "有人跟我说" for a named source and "word is" / "都在传" for `HEARSAY`.

3. **A reflect job carries no circumstances.** `LearnedRule.when` is a list of `CtxAtom`, but
   `DeliberationJob::Reflect` gives the episodes as prose. Suggested: `ctx: Vec<CtxAtom>` (what held when the
   blamed episode happened).
   Workaround: the stand-in looks for rain / night / dawn words in the episode text; the model picks atoms
   from the fixed list on its own reading of the prose.
