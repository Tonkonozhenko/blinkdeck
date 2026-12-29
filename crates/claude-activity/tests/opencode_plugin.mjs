// Feeds events, in the form opencode 2.4.4 sends them, to the plugin. Usage: node opencode_plugin.mjs <plugin> <state dir>
import assert from "node:assert/strict"
import { mkdirSync, readFileSync, readdirSync, rmSync, writeFileSync } from "node:fs"
import { pathToFileURL } from "node:url"

const [, , pluginFile, dir] = process.argv
const { default: plugin } = await import(pathToFileURL(pluginFile).href)

const sessions = new Map()
const session = (id, more = {}) =>
  sessions.set(id, {
    id,
    cost: 0,
    tokens: tokens(0, 0),
    time: { created: 0 },
    location: { directory: "/home/u/shop" },
    ...more,
  })
const tokens = (input, output) => ({ input, output, reasoning: 1, cache: { read: 1000, write: 2 } })

function start() {
  const waiting = []
  let wake = () => {}
  let idle
  let closed = false
  const stop = plugin.setup({
    session: {
      get: async ({ sessionID }) => sessions.get(sessionID) ?? Promise.reject(new Error("no session")),
      hook: async (name, callback) => {
        assert.equal(name, "experimental.idle")
        idle = callback
      },
    },
    event: {
      async *subscribe({ signal }) {
        signal.addEventListener("abort", () => ((closed = true), wake()))
        while (!closed) {
          while (waiting.length > 0) yield waiting.shift()
          await new Promise((resolve) => (wake = resolve))
        }
      },
    },
  })
  const settle = () => new Promise((resolve) => setTimeout(resolve, 15))
  return {
    async send(type, data, created = now) {
      waiting.push({ type, data, created })
      wake()
      await settle()
    },
    async idle(sessionID, background) {
      assert.equal(idle({ sessionID, background }), undefined, "opencode must not wait")
      await settle()
    },
    stop,
  }
}

const now = new Date(2026, 11, 27, 12).getTime()
const read = (id) => JSON.parse(readFileSync(`${dir}/${id}.json`, "utf8"))
const state = (id) => [read(id).state, read(id).detail]
let server = start()
const { send } = server

// a new session, one turn with a permission prompt
session("ses_a")
await send("session.created", { sessionID: "ses_a", location: { directory: "/home/u/shop" } })
assert.deepEqual(state("ses_a"), ["idle", null])
assert.equal(read("ses_a").pid, process.pid)
await send("session.execution.started", { sessionID: "ses_a" })
await send("session.renamed", { sessionID: "ses_a", title: "Fix the cart" })
await send("session.step.started", { sessionID: "ses_a", model: { id: "m1", providerID: "p" } })
assert.deepEqual(state("ses_a"), ["working", null])
await send("permission.asked", { id: "per_1", sessionID: "ses_a", action: "shell", resources: ["rm SECRET"] }, now + 5000)
assert.deepEqual(state("ses_a"), ["needs-permission", "shell"])
assert.equal(read("ses_a").since, now / 1000 + 5)
await send("permission.replied", { sessionID: "ses_a", requestID: "per_1", reply: "once" })
assert.deepEqual(state("ses_a"), ["working", null])
await send("form.created", { form: { id: "frm_1", sessionID: "ses_a", title: "SECRET" } })
assert.deepEqual(state("ses_a"), ["waiting-input", "question"])
await send("form.replied", { id: "frm_1", sessionID: "ses_a", answer: { q: "SECRET" } })
assert.deepEqual(state("ses_a"), ["working", null])

// lines: numbers of edit and patch, a new file, an overwritten one
const tool = async (id, name, input, output) => {
  await send("session.tool.input.started", { sessionID: "ses_a", id, name })
  await send("session.tool.called", { sessionID: "ses_a", id, input })
  await send("session.tool.success", { sessionID: "ses_a", id, ...output })
}
const text = (text) => ({ content: [{ type: "text", text }] })
await tool("c1", "edit", {}, { ...text("SECRET"), metadata: { files: [{ additions: 3, deletions: 2 }] } })
await tool("c2", "write", { content: "SECRET\ntwo\n" }, text("Created file successfully: a.txt"))
await tool("c3", "write", { content: "SECRET\ntwo\n" }, text("Wrote file successfully: a.txt"))
assert.deepEqual([read("ses_a").usage.lines_added, read("ses_a").usage.lines_removed], [5, 2])

// a subagent belongs to the session that started it
session("ses_child", { parentID: "ses_a" })
await send("session.created", { sessionID: "ses_child", parentID: "ses_a" })
await send("session.execution.started", { sessionID: "ses_child" })
await send("permission.asked", { id: "per_2", sessionID: "ses_child", action: "edit" })
assert.deepEqual(state("ses_a"), ["needs-permission", "edit"])
await send("permission.replied", { sessionID: "ses_child", requestID: "per_2" })
await send("session.usage.updated", { sessionID: "ses_child", cost: 0.25, tokens: tokens(10, 5) })
await send("session.usage.updated", { sessionID: "ses_a", cost: 0.5, tokens: tokens(100, 50) })
await send("session.usage.updated", { sessionID: "ses_a", cost: 0.75, tokens: tokens(200, 60) })
const { usage, days } = read("ses_a")
assert.deepEqual([usage.cost_usd, usage.input_tokens, usage.output_tokens], [1, 214, 67])
assert.deepEqual(days, { "2026-12-27": usage })
assert.equal(read("ses_a").title, "Fix the cart")

// background work keeps the session working until its notice wakes it
await send("session.execution.succeeded", { sessionID: "ses_child" })
await server.idle("ses_a", [{ kind: "shell", sessionID: "ses_a", command: "SECRET" }, { kind: "shell", sessionID: "ses_child" }])
await send("session.execution.succeeded", { sessionID: "ses_a" })
assert.deepEqual(state("ses_a"), ["working", "1 bg task"])
assert.equal(read("ses_a").background_only, true)
await send("session.execution.started", { sessionID: "ses_a" })
await server.idle("ses_a", [])
await send("session.execution.failed", { sessionID: "ses_a", error: { message: "SECRET" } })
assert.deepEqual(state("ses_a"), ["waiting-input", null])

// an older session: what it cost before is not today's
session("ses_old", { cost: 2, tokens: tokens(1000, 100), title: "Old", time: { created: 1, busy: 2 } })
await send("session.renamed", { sessionID: "ses_old", title: "Old" })
assert.ok(!readdirSync(dir).includes("ses_old.json"), "a new title is no activity")
await send("session.execution.started", { sessionID: "ses_old" })
await send("session.usage.updated", { sessionID: "ses_old", cost: 2.1, tokens: tokens(1010, 101) })
assert.ok(Math.abs(read("ses_old").usage.cost_usd - 2.1) < 1e-9)
assert.ok(Math.abs(read("ses_old").days["2026-12-27"].cost_usd - 0.1) < 1e-9)

// a reloaded plugin continues, also in the middle of a prompt
await send("permission.asked", { id: "per_3", sessionID: "ses_old", action: "shell" })
server.stop()
server = start()
await server.send("permission.replied", { sessionID: "ses_old", requestID: "per_3" })
assert.deepEqual(state("ses_old"), ["working", null])
assert.equal(read("ses_old").started_at, now / 1000)

// a session last worked on by another process: only activity here takes it over
const foreign = { ...read("ses_old"), pid: 1, proc_start: "1", state: "needs-permission", detail: "shell" }
writeFileSync(`${dir}/ses_old.json`, JSON.stringify(foreign))
await server.send("session.renamed", { sessionID: "ses_old", title: "New" })
assert.deepEqual([read("ses_old").pid, read("ses_old").title, read("ses_old").state], [1, "New", "needs-permission"])
await server.send("session.execution.started", { sessionID: "ses_old" }, now + 60_000)
assert.deepEqual([read("ses_old").pid, read("ses_old").started_at], [process.pid, now / 1000 + 60])
assert.deepEqual(state("ses_old"), ["working", null])

// ends of a session
await server.send("session.execution.interrupted", { sessionID: "ses_old", reason: "shutdown" })
assert.deepEqual(state("ses_old"), ["working", null])
await server.send("session.execution.interrupted", { sessionID: "ses_old", reason: "user" })
assert.deepEqual(state("ses_old"), ["waiting-input", null])
await server.send("session.archived", { sessionID: "ses_old" })
assert.equal(read("ses_old").ended, true)
await server.send("session.unarchived", { sessionID: "ses_old" })
assert.equal(read("ses_old").ended, false)
await server.send("session.deleted", { sessionID: "ses_a" })
assert.equal(read("ses_a").ended, true)

assert.deepEqual(readdirSync(dir).sort(), ["ses_a.json", "ses_old.json"], "no subagent, no temporary files")
for (const name of readdirSync(dir)) assert.ok(!readFileSync(`${dir}/${name}`, "utf8").includes("SECRET"))

// errors stay inside, and later events still work
await server.send("session.execution.started", { sessionID: "ses_unknown" })
await server.send("session.execution.started", { sessionID: "../../x" })
await server.send("session.usage.updated", undefined)
rmSync(dir, { recursive: true })
writeFileSync(dir, "not a directory")
await server.send("session.execution.started", { sessionID: "ses_old" })
rmSync(dir)
mkdirSync(dir)
await server.send("session.execution.started", { sessionID: "ses_old" })
assert.deepEqual(state("ses_old"), ["working", null])
server.stop()
