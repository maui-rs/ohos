import { test } from "node:test";
import assert from "node:assert/strict";
import { EventQueue } from "../platforms/ohos/Transport.ts";

test("synchronous events never occupy async reply slots", async () => {
  const queue = new EventQueue();
  for (let i = 0; i < 2048; ++i) {
    await queue.notify("sample", [i], false);
    const event = await queue.next();
    assert.equal(event.needsReply, false);
    assert.deepEqual(event.args, [i]);
  }
});

test("forget, delayed completion and detach release pending requests", async () => {
  const queue = new EventQueue();
  const pending = queue.notify("async", [1], true);
  const event = await queue.next();
  queue.reply(event.sequence, 42);
  assert.equal(await pending, 42);
  assert.throws(() => queue.reply(event.sequence, 8));
  const stale = queue.notify("stale", [], true);
  queue.forget("stale");
  assert.equal(await stale, null);
  const next = queue.next();
  queue.detach();
  assert.equal(await next, null);
});
