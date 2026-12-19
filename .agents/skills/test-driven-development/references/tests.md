# Choosing the test boundary

Start with the requirement or incident and the checks already there. Keep the reported input, failure point and caller-visible symptom. Correct rows alone can't rule out a stale response. Assert what the caller relies on, not incidental formatting or a particular implementation.

Name a plausible defect. If the test would still pass with the wrong branch, a missing write or a duplicate send, change the input, assertion or boundary. To demonstrate sensitivity, run the **unchanged test** against a known broken revision or an isolated copy with that fault. Editing the expected answer demonstrates a mismatch, not detection of the fault.

Choose the cheapest check **in which the defect can occur and be observed**. Add another level only for a different risk. Say what's real, what's substituted and which material claim remains untested. A coverage target doesn't make that decision.

| What might break? | What to exercise | What this misses |
| --- | --- | --- |
| A calculation or decision | Call the public operation with values that distinguish the branches, especially at a cutoff. Use independently worked answers. | Whether the caller supplied the right inputs |
| An adapter sends or interprets the wrong message | Run the real adapter against a contract-backed peer or [double](mocking.md). Check the outgoing message and the caller's result on success and refusal. | A stub doesn't verify the live peer. Even [provider contract verification](https://docs.pact.io/consumer/contract_tests_not_functional_tests) doesn't prove the provider committed a write. |
| A write is lost or only partly applied | Run the operation against isolated real storage and inspect the result after it finishes. | An ordinary success doesn't test interruption or contention. |
| Parts work alone but fail together | Drive a narrow end-to-end path through the actual handoffs and observe the final result. | A fake at the last hop proves at most what reached it, not delivery beyond it. |

## Failure after a side effect

Assert **which failure** reached the caller and **what survived**. An unawaited rejection, any exception at all, or a failure before the first write can make a broken rollback look correct.

For a transaction, use a disposable database with the relevant engine, schema and isolation level. Commit setup separately. Exercise the real commit, not an outer test transaction that always rolls back. Read from a fresh session after completion, bypassing caches. A read on the writer's connection can see [its own uncommitted changes](https://www.postgresql.org/docs/current/transaction-iso.html#XACT-READ-COMMITTED).

For example, a successful import must leave the batch and its rows linked. Force a later insert to fail **after** the batch write. Confirm the intended failure was reached and neither the new batch nor any rows survived. Use the public read path if it exposes the guarantee; a direct storage check is appropriate when the stored effect itself is the contract, not to pin a private layout.

If the report is **process death**, a caught exception exercises a different path. Stop only an isolated test worker abruptly at the observed interruption point, verify how it exited, then reopen the same store and inspect it before retry or cleanup can mask a partial result. If the symptom appeared after restart, also drive recovery and check the exact final result. This doesn't simulate a power loss.

## Make the race happen

A start barrier, parallel promises or repeated runs can all pass with serial execution. For a database race, use independent transactions on separate connections. Force or observe overlap **at the contested operation**. Bound the wait and release locks and workers even on failure. If the schedule wasn't reached, the race is untested.

For example, two editors submit changes to the same revision. On a blocking PostgreSQL update path:

1. In a third transaction, [lock the fixture row](https://www.postgresql.org/docs/current/explicit-locking.html#LOCKING-ROWS) with `SELECT … FOR UPDATE`.
2. Start both real edits. Confirm both sessions are waiting on that lock, directly or through the [blocking chain](https://www.postgresql.org/docs/current/functions-info.html#FUNCTIONS-INFO-SESSION-TABLE), before releasing it. For a nonblocking path, coordinate at the relevant decision instead.
3. Collect both outcomes. If the contract says one save and one stale-revision rejection, a timeout is not a valid loser. From a fresh reader, match the committed content and any promised effects to the successful editor. One final row alone also fits two successes with the last write winning.

This exercises one interleaving, not every possible schedule.
