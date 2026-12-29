// Installed by @PROGRAM@ (install-hooks); replaced on update, removed by uninstall-hooks.
//
// Records the state of opencode sessions for the external displays: one JSON file per session of the
// user, with titles, names and numbers only. Never copy text of prompts, replies, questions or tools.
// Runs inside the opencode server, so nothing here may throw or wait on opencode's behalf.

import { mkdirSync, readFileSync, renameSync, rmSync, writeFileSync } from "node:fs"
import { join } from "node:path"

const STATE_DIR = "@STATE_DIR@"
const VERSION = 1

const EVENTS = [
  "session.created",
  "session.renamed",
  "session.moved",
  "session.archived",
  "session.unarchived",
  "session.deleted",
  "session.execution.started",
  "session.execution.succeeded",
  "session.execution.failed",
  "session.execution.interrupted",
  "session.step.started",
  "session.step.ended",
  "session.tool.input.started",
  "session.tool.called",
  "session.tool.success",
  "session.tool.failed",
  "session.usage.updated",
  "permission.asked",
  "permission.replied",
  "form.created",
  "form.replied",
  "form.cancelled",
]

const PID = process.pid

/** Tells this process from a later one with the same id (Linux only). */
const PROC_START = (() => {
  try {
    const stat = readFileSync("/proc/self/stat", "utf8")
    return stat.slice(stat.lastIndexOf(")") + 2).split(" ")[19] ?? null
  } catch {
    return null
  }
})()

const file = (id) => join(STATE_DIR, `${id}.json`)
const validID = (id) => typeof id === "string" && /^[A-Za-z0-9_-]{1,128}$/.test(id)
const number = (x) => (Number.isFinite(x) ? x : 0)

function read(id) {
  try {
    const record = JSON.parse(readFileSync(file(id), "utf8"))
    return record?.version === VERSION && record.session_id === id ? record : undefined
  } catch {
    return undefined
  }
}

function write(record) {
  // per process: another server may write the same session
  const temporary = join(STATE_DIR, `.${record.session_id}.${PID}.tmp`)
  try {
    mkdirSync(STATE_DIR, { recursive: true, mode: 0o700 })
    writeFileSync(temporary, JSON.stringify(record), { mode: 0o600 })
    renameSync(temporary, file(record.session_id))
  } catch {
    // the displays then miss this change; opencode must not notice
    try {
      rmSync(temporary, { force: true })
    } catch {}
  }
}

/** The local calendar day, like `2026-12-27`. */
function day(ms) {
  const d = new Date(ms)
  const two = (n) => String(n).padStart(2, "0")
  return `${d.getFullYear()}-${two(d.getMonth() + 1)}-${two(d.getDate())}`
}

const counters = () => ({ cost_usd: 0, input_tokens: 0, output_tokens: 0, lines_added: 0, lines_removed: 0 })

/** Cache reads are left out and reasoning is output, as for Claude Code. */
const usage = (data) => ({
  cost_usd: number(data?.cost),
  input_tokens: number(data?.tokens?.input) + number(data?.tokens?.cache?.write),
  output_tokens: number(data?.tokens?.output) + number(data?.tokens?.reasoning),
})

/** Add to the session, and to the day of `ms` unless that is undefined. */
function add(record, values, ms) {
  const targets = [record.usage]
  if (ms !== undefined) targets.push((record.days[day(ms)] ??= counters()))
  for (const target of targets) for (const [key, value] of Object.entries(values)) target[key] += value
}

function create(info, ms) {
  return {
    version: VERSION,
    session_id: info.id,
    pid: null,
    proc_start: null,
    title: info.title ?? null,
    cwd: info.location?.directory ?? "",
    model: info.model?.id ?? null,
    state: "idle",
    detail: null,
    // working only because of background tasks
    background_only: false,
    since: ms / 1000,
    started_at: ms / 1000,
    last_reply: null,
    updated_at: ms / 1000,
    ended: info.time?.archived !== undefined,
    usage: counters(),
    days: {},
    // what follows is for this plugin, not for the displays; keys are ids of the session and its subagents
    prompted: info.time?.busy !== undefined,
    executing: [],
    pending: {},
    background: {},
    counted: {},
  }
}

const owned = (record) => record.pid === PID && record.proc_start === PROC_START

/** This server works on the session now. */
function claim(record, ms) {
  if (owned(record)) return
  Object.assign(record, { pid: PID, proc_start: PROC_START, started_at: ms / 1000 })
  // whatever ran or waited did so in the other process
  Object.assign(record, { executing: [], pending: {}, background: {} })
}

function derive(record, ms) {
  const pending = Object.values(record.pending)
  const permission = pending.find((p) => p.action !== null)
  const background = Object.values(record.background).reduce((sum, n) => sum + n, 0)
  let state = record.prompted ? "waiting-input" : "idle"
  let detail = null
  let background_only = false
  if (permission) {
    state = "needs-permission"
    detail = permission.action
  } else if (pending.length > 0) {
    state = "waiting-input"
    detail = "question"
  } else if (record.executing.length > 0 || background > 0) {
    state = "working"
    background_only = record.executing.length === 0
    if (background > 0 && !record.executing.includes(record.session_id))
      detail = `${background} bg task${background === 1 ? "" : "s"}`
  }
  if (state !== record.state || (detail === "question") !== (record.detail === "question")) record.since = ms / 1000
  Object.assign(record, { state, detail, background_only })
}

const without = (list, item) => list.filter((x) => x !== item)

function forget(record, id) {
  record.executing = without(record.executing, id)
  delete record.background[id]
  for (const [key, p] of Object.entries(record.pending)) if (p.session === id) delete record.pending[key]
}

export default {
  id: "@PROGRAM@",
  setup(ctx) {
    /** Subagent or session -> the session of the user it belongs to. */
    const roots = new Map()
    /** Running tool calls -> tool name and, for `write`, the number of lines. */
    const calls = new Map()

    const get = (sessionID) => ctx.session.get({ sessionID })

    async function rootOf(id) {
      const chain = []
      let current = id
      while (!roots.has(current)) {
        chain.push(current)
        const parent = (await get(current)).parentID
        if (!parent || chain.includes(parent)) break
        current = parent
      }
      const root = roots.get(current) ?? current
      for (const each of chain) roots.set(each, root)
      return root
    }

    /** Usage from before we knew the session counts for it, but not for today. */
    async function baseline(record, id, fresh = false) {
      if (record.counted[id]) return
      const before = usage(fresh ? undefined : await get(id))
      record.counted[id] = before
      add(record, before)
    }

    /**
     * Apply `change` to the record of the session; `activity` also creates and claims it. `fresh`: the
     * session was created just now.
     */
    async function update(id, ms, activity, change, fresh = false) {
      if (!validID(id)) return
      const root = await rootOf(id)
      if (!validID(root)) return
      let record = read(root)
      if (!record) {
        if (!activity) return
        record = create(await get(root), ms)
      }
      const before = JSON.stringify(record)
      if (activity) {
        claim(record, ms)
        await baseline(record, id, fresh)
        await baseline(record, root)
      }
      await change(record, root === id)
      // another server decides about the state of its sessions
      if (owned(record)) derive(record, ms)
      if (JSON.stringify(record) === before) return
      record.updated_at = ms / 1000
      write(record)
    }

    async function handle({ type, data, created }) {
      const ms = Number.isFinite(created) ? created : Date.now()
      const id = data?.sessionID ?? data?.form?.sessionID
      switch (type) {
        case "session.created":
          roots.set(id, data.parentID ? await rootOf(data.parentID) : id)
          return update(id, ms, true, () => {}, true)
        case "session.renamed":
          return update(id, ms, false, (r, root) => {
            if (root) r.title = data.title ?? null
          })
        case "session.moved":
          return update(id, ms, false, (r, root) => {
            if (root) r.cwd = data.location?.directory ?? r.cwd
          })
        case "session.archived":
        case "session.deleted":
          await update(id, ms, false, (r, root) => {
            forget(r, id)
            if (root) r.ended = true
          })
          if (type === "session.deleted") roots.delete(id)
          return
        case "session.unarchived":
          return update(id, ms, false, (r, root) => {
            if (root) r.ended = false
          })
        case "session.execution.started":
          return update(id, ms, true, (r) => {
            r.prompted = true
            // active today, whatever comes of it
            r.days[day(ms)] ??= counters()
            r.executing = [...without(r.executing, id), id]
            delete r.background[id]
          })
        case "session.execution.interrupted":
          // the server is ending; the displays see that by its process
          if (data.reason === "shutdown") return
        // falls through
        case "session.execution.succeeded":
        case "session.execution.failed":
          return update(id, ms, false, (r) => {
            r.executing = without(r.executing, id)
          })
        case "session.step.started":
          return update(id, ms, false, (r, root) => {
            if (root) r.model = data.model?.id ?? r.model
          })
        case "session.step.ended":
          return update(id, ms, false, (r) => {
            r.last_reply = ms / 1000
          })
        case "session.usage.updated":
          return update(id, ms, false, async (r) => {
            await baseline(r, id)
            const now = usage(data)
            const last = r.counted[id]
            const grown = Object.fromEntries(Object.keys(now).map((k) => [k, Math.max(0, now[k] - last[k])]))
            if (Object.values(grown).every((n) => n === 0)) return
            add(r, grown, ms)
            // never lower: the baseline can be newer than this event
            r.counted[id] = Object.fromEntries(Object.keys(now).map((k) => [k, Math.max(now[k], last[k])]))
          })
        case "session.tool.input.started":
          calls.set(data.id, { name: data.name, lines: 0 })
          return
        case "session.tool.called": {
          const call = calls.get(data.id)
          const content = data.input?.content
          if (call?.name === "write" && typeof content === "string" && content !== "")
            call.lines = content.split("\n").length - (content.endsWith("\n") ? 1 : 0)
          return
        }
        case "session.tool.failed":
          calls.delete(data.id)
          return
        case "session.tool.success": {
          const call = calls.get(data.id)
          calls.delete(data.id)
          const changed = { lines_added: 0, lines_removed: 0 }
          const files = data.metadata?.files
          if (Array.isArray(files))
            for (const f of files) {
              changed.lines_added += number(f?.additions)
              changed.lines_removed += number(f?.deletions)
            }
          // `write` gives no numbers; what it replaced in an existing file is unknown
          else if (call?.lines && data.content?.[0]?.text?.startsWith("Created file")) changed.lines_added = call.lines
          if (changed.lines_added + changed.lines_removed === 0) return
          return update(id, ms, false, (r) => add(r, changed, ms))
        }
        case "permission.asked":
          return update(id, ms, true, (r) => {
            r.pending[data.id] = { session: id, action: String(data.action).slice(0, 200) }
          })
        case "form.created":
          return update(id, ms, true, (r) => {
            r.pending[data.form.id] = { session: id, action: null }
          })
        case "permission.replied":
        case "form.replied":
        case "form.cancelled":
          return update(id, ms, false, (r) => {
            delete r.pending[data.requestID ?? data.id]
          })
      }
    }

    // one after the other, so that no change to a record gets lost
    let queue = Promise.resolve()
    const enqueue = (task) => {
      queue = queue.then(task).catch(() => {})
    }

    const stop = new AbortController()
    void (async () => {
      for await (const event of ctx.event.subscribe({ types: EVENTS, signal: stop.signal })) enqueue(() => handle(event))
    })().catch(() => {})

    // Comes right before the end of an execution, with the background tasks still running. Experimental
    // in opencode: without it, such a session waits for the user.
    try {
      const registered = ctx.session.hook("experimental.idle", ({ sessionID, background }) => {
        const count = background.filter((b) => b.sessionID === sessionID).length
        enqueue(() =>
          update(sessionID, Date.now(), false, (r) => {
            if (count > 0) r.background[sessionID] = count
            else delete r.background[sessionID]
          }),
        )
      })
      Promise.resolve(registered).catch(() => {})
    } catch {}

    return () => stop.abort()
  },
}
