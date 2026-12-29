# Task summary

Use the opening for `flight-plan` and freeform. Use the closing for testing handoff, freeform close, halt, blocked exit and docking. Turn end alone needs no handoff. The tracker exception is below.

## The operator summary

Write for a phone. Start with Goal or Result. Keep the labels in order. Before Details use everyday words, the operator's terms and one real example. Explain unfamiliar terms. Put technical names, paths, commands, steps, links, identifiers and backticks under Details.

Check the exact draft locally before sending it unchanged. At most 200 words and zero backticks before Details, 350 words overall. Link longer evidence in the pull request, notes or receipt. Lead with blockers, failed proof or an unclean merge.

Post each open operator decision on the [board](../board/SKILL.md) first where available. Give options and one recommendation per decision in Your call. Put tradeoffs, numbers and the board link in Details.

## The opening message

```markdown
**Goal** <today's problem, one example and what the user gets>
**Plan** <smallest path, what goes and why, then what you will do>
**New** <each addition, what it replaces or why nothing can go, what you tried and why it failed, or "Nothing new.">
**Your call** <choices and recommendation or "There is no open choice, I start now.">
**Risk** <main failure>
**Proof** <proof depth and each action that only the operator can take, named as what they do>

**Details**
<decisions, reading and build, first acceptance command and expected result, exclusions and notes path>
```

Include new rules, processes, commands, credentials, schemas, setup, tests, documents, file kinds and recurring records under New. Keep sensitive values out.

## The closing message

At testing handoff start with a failed or blocked check and its effect, otherwise what the operator should try. Open Details with the link or steps and expected results. Include exact status and later fixes. Ask once for the remaining operator checks. When none remain and the required proof permits it, ask only for acceptance of the evidence. Keep separate consent on its own route. At a halt name the cause and lead Your move with the recommendation.

```markdown
**Result** <outcome in one sentence>
**Proven** <start with "In the real system" or "Local only", then how you know>
**Weak** <missing proof, risk and ease of undoing the change>
**Your move** <one action in plain words>

**Details**
- <remaining operator checks, if any>
- <issue link and operator decisions that changed its scope>
- <one bullet per finding and per scenario that did not pass, action and reason, or "There were no findings.">
- <reviews and tests run, missing reviews and unrun tests separately>
- Live check: <spine only, PASS, FAIL, OWED or N/A with command and observed result, exact owed command or reason>
- <pull request link, merge state and location of changed file list>
```

## Ticket updates

For a ticket with a `fields/<plot>/tickets.md` definition, read that definition and the live ticket through its read route at spine testing handoff or freeform close. Append **Ticket updates** outside the limits. Number each applicable update. Give ticket, last update time and field with current and proposed values or exact comment. Flag unverified mappings or facts. Keep the exact list and verbatim answer in task notes. The operator may approve all, selected numbers, edited text or none. Silence grants nothing. Docking sends only the exact approved updates. Without a definition omit this section.

The tracker closing comment keeps the same summary and full detail without an overall limit. Name each changed file and role on one line. Replace local pointers with their facts. End with three lines covering what worked, what went wrong including every operator intervention and step that changed no decision, and what to change.

## Evidence

Use current notes, Git and producer receipts directly. Keep each fact once and originals with producers. Preserve exact verdicts, scenario statuses and uncertainty in Details or linked evidence. Leave passed scenarios in evidence. Missing evidence stays unproven. Make each finding traceable. At docking use links that survive cleanup.

Write no extra report file. Report before asking in the same handoff. Replace stale results after a fix or review. Never infer consent, change a verdict or claim future cleanup. These formats grant no authority.
