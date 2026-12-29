// Runs turns in an installed opencode, with a home of its own and a fake model, and checks what the
// plugin records. Usage: node opencode_real.mjs <plugin with @STATE_DIR@> <empty directory>
import assert from "node:assert/strict"
import { spawn } from "node:child_process"
import { existsSync, mkdirSync, readFileSync, readdirSync, writeFileSync } from "node:fs"
import http from "node:http"
import { join } from "node:path"

const [, , pluginFile, dir] = process.argv
const state = join(dir, "state")
const project = join(dir, "project")
const plugins = join(dir, "config/opencode/plugins/claude-external-display")
mkdirSync(project, { recursive: true })
mkdirSync(join(dir, "config/opencode"), { recursive: true })
const install = (stateDir) => {
  mkdirSync(plugins, { recursive: true })
  writeFileSync(join(plugins, "index.js"), readFileSync(pluginFile, "utf8").replace('"@STATE_DIR@"', JSON.stringify(stateDir)))
}

/** The model: with `turn` in the last prompt it writes a file, runs a command, then answers. */
const model = http.createServer((request, response) => {
  let body = ""
  request.on("data", (chunk) => (body += chunk))
  request.on("end", () => {
    const { messages = [], tools = [] } = JSON.parse(body || "{}")
    const send = (delta, finish_reason = null, more = {}) => {
      const chunk = { id: "x", object: "chat.completion.chunk", created: 1, model: "m", ...more }
      response.write(`data: ${JSON.stringify({ ...chunk, choices: [{ index: 0, delta, finish_reason }] })}\n\n`)
    }
    const usage = { prompt_tokens: 100, completion_tokens: 10, total_tokens: 110 }
    const call = (id, name, input) => {
      send({ role: "assistant", tool_calls: [{ index: 0, id, type: "function", function: { name, arguments: JSON.stringify(input) } }] })
      send({}, "tool_calls", { usage })
    }
    response.writeHead(200, { "content-type": "text/event-stream" })
    const prompt = messages.findLastIndex((m) => m.role === "user")
    const steps = messages.slice(prompt).filter((m) => m.role === "tool").length
    if (tools.length > 0 && JSON.stringify(messages[prompt]).includes("turn") && steps < 2) {
      if (steps === 0) call("w", "write", { path: "a.txt", content: "MARKER one\ntwo\n" })
      else call("s", "shell", { command: "echo MARKER", description: "MARKER" })
    } else {
      // a title request has no tools
      send({ role: "assistant", content: tools.length > 0 ? "MARKER reply" : "Nice title" })
      send({}, "stop", { usage })
    }
    response.end("data: [DONE]\n\n")
  })
})
await new Promise((resolve) => model.listen(0, "127.0.0.1", resolve))
const cost = [{ input: 1000, output: 2000, cache: { read: 0, write: 0 } }]
const config = {
  model: "fake/m",
  permissions: [{ action: "shell", resource: "*", effect: "ask" }],
  providers: {
    fake: {
      name: "Fake",
      package: "@opencode/ai/providers/openai-compatible",
      settings: { baseURL: `http://127.0.0.1:${model.address().port}/v1`, apiKey: "x" },
      models: {
        m: { name: "m", capabilities: { tools: true, input: ["text"], output: ["text"] }, limit: { context: 100000, output: 1000 }, cost },
      },
    },
  },
}
writeFileSync(join(dir, "config/opencode/opencode.json"), JSON.stringify(config))

const children = []
async function serve() {
  const child = spawn("opencode", ["serve", "--port", "0", "--hostname", "127.0.0.1"], {
    cwd: project,
    stdio: ["ignore", "pipe", "inherit"],
    env: {
      PATH: process.env.PATH,
      HOME: join(dir, "home"),
      XDG_CONFIG_HOME: join(dir, "config"),
      XDG_DATA_HOME: join(dir, "data"),
      XDG_STATE_HOME: join(dir, "opencode-state"),
      XDG_CACHE_HOME: join(dir, "cache"),
      OPENCODE_PASSWORD: "test",
    },
  })
  children.push(child)
  const url = await new Promise((resolve, reject) => {
    let out = ""
    child.stdout.on("data", (chunk) => {
      out += chunk
      const found = out.match(/http:\/\/127\.0\.0\.1:\d+/)
      if (found) resolve(found[0])
    })
    child.on("exit", () => reject(new Error(`opencode ended: ${out}`)))
  })
  const api = async (method, path, data) => {
    const headers = { authorization: `Basic ${btoa("opencode:test")}`, "content-type": "application/json" }
    const response = await fetch(url + path, { method, headers, body: data && JSON.stringify(data) })
    const text = await response.text()
    assert.ok(response.ok, `${method} ${path}: ${response.status} ${text}`)
    return text ? JSON.parse(text).data : undefined
  }
  return { api, child }
}

async function until(what, check) {
  const end = Date.now() + 20_000
  let last
  while (Date.now() < end) {
    try {
      const value = await check()
      if (value) return value
    } catch (error) {
      last = error
    }
    await new Promise((resolve) => setTimeout(resolve, 20))
  }
  throw new Error(`timeout: ${what} ${last ?? ""}`)
}
const record = (id) => JSON.parse(readFileSync(join(state, `${id}.json`), "utf8"))
const idle = (api, id) => until("end of the turn", async () => (await api("GET", `/api/session/${id}`)).outcome === "succeeded")

try {
  // before the plugin is installed: the usage of this turn is not today's later
  const { api, child } = await serve()
  const { id } = await api("POST", "/api/session", { location: { directory: project } })
  const prompt = (text) => api("POST", `/api/session/${id}/prompt`, { text })
  await prompt("MARKER hello")
  await idle(api, id)
  const before = await api("GET", `/api/session/${id}`)
  assert.ok(before.cost > 0 && !existsSync(state))

  // the running server loads it by itself
  install(state)
  await new Promise((resolve) => setTimeout(resolve, 3000))
  await prompt("MARKER turn")
  await until("permission prompt", () => record(id).state === "needs-permission")
  const asked = record(id)
  assert.deepEqual([asked.detail, asked.pid, asked.cwd, asked.model], ["shell", child.pid, project, "m"])
  await api("POST", `/api/session/${id}/permission/${Object.keys(asked.pending)[0]}/reply`, { decision: "once" })
  await until("end", () => record(id).state === "waiting-input")
  const after = await until("usage", async () => {
    const info = await api("GET", `/api/session/${id}`)
    return Math.abs(info.cost - record(id).usage.cost_usd) < 1e-9 && info
  })
  const done = record(id)
  assert.equal(done.usage.input_tokens, after.tokens.input)
  assert.equal(done.usage.output_tokens, after.tokens.output)
  assert.equal(done.usage.lines_added, 2)
  assert.equal(done.title, after.title)
  const [today] = Object.values(done.days)
  assert.ok(Math.abs(today.cost_usd - (after.cost - before.cost)) < 1e-9, `${today.cost_usd}`)
  for (const name of readdirSync(state)) assert.ok(!readFileSync(join(state, name), "utf8").includes("MARKER"))

  // a state directory that cannot be created
  install("/dev/null/state")
  const second = await serve()
  const other = await second.api("POST", "/api/session", { location: { directory: project } })
  await second.api("POST", `/api/session/${other.id}/prompt`, { text: "hello" })
  await idle(second.api, other.id)
} finally {
  for (const child of children) child.kill()
  model.close()
}
