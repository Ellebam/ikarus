// Stands for the three fronts of the service in the proof. Each runs as a user of its own:
// `open` faces the computers, `private` knows who somebody is, `relay` fetches the public key.
// Every name, pass and key here is made up for one run. The open front writes down what it saw,
// so the proof can search the log of the service for it.
import { appendFileSync, existsSync, readFileSync, rmSync } from 'node:fs'
import http from 'node:http'
import https from 'node:https'
import net from 'node:net'

const RUN = '/t/run'
const side = process.argv[2]
const people = { '127.0.0.21': 'ann@example.invalid', '127.0.0.22': 'ben@example.invalid', '127.0.0.23': 'eve@example.invalid' }
const tls = () => ({ key: readFileSync(`${RUN}/tls.key`), cert: readFileSync(`${RUN}/tls.crt`) })

const read = async (stream) => {
  const parts = []
  for await (const part of stream) parts.push(part)
  return Buffer.concat(parts)
}

function pass(request, body, headers, answer, failed) {
  const { 'transfer-encoding': _, ...rest } = request.headers
  const options = { socketPath: `${RUN}/sockets/${side}/socket`, path: request.url, method: request.method }
  const call = http.request({ ...options, headers: { ...rest, 'content-length': body.length, ...headers } }, answer)
  call.on('error', failed)
  call.end(body)
}

async function forward(request, response, headers) {
  const body = await read(request)
  const gone = () => response.headersSent || response.writeHead(502).end()
  pass(request, body, headers, async (back) => {
    const text = await read(back)
    if (side === 'open') {
      const json = (data) => { try { return JSON.parse(data) } catch { return {} } }
      const line = { at: Date.now(), call: request.url, pass: request.headers.authorization, ask: json(body), status: back.statusCode, answer: json(text) }
      // The service did its work, and the answer never reaches the computer.
      const lost = `${RUN}/lose${request.url.replaceAll('/', '-')}`
      line.lost = existsSync(lost)
      appendFileSync(`${RUN}/calls.jsonl`, JSON.stringify(line) + '\n')
      if (line.lost) {
        if (readFileSync(lost, 'utf8') === 'once') rmSync(lost)
        return request.socket.destroy()
      }
    }
    response.writeHead(back.statusCode, back.headers).end(text)
  }, gone)
}

function toRelay(request, response) {
  const call = http.request({ port: 8080, path: request.url, method: request.method, headers: request.headers }, (back) => {
    response.writeHead(back.statusCode, back.headers)
    back.pipe(response)
  })
  call.on('error', () => response.writeHead(502).end())
  request.pipe(call)
}

if (side === 'open') {
  const server = https.createServer(tls(), (request, response) =>
    request.headers.host === 'login.ikarus.test'
      ? void forward(request, response, { 'x-client-address': request.socket.remoteAddress })
      : toRelay(request, response))
  server.on('upgrade', (request, socket, head) => {
    const to = net.connect(8080, '127.0.0.1', () => {
      const lines = Object.entries(request.headers).map(([name, value]) => `${name}: ${value}`)
      to.write(`${request.method} ${request.url} HTTP/1.1\r\n${lines.join('\r\n')}\r\n\r\n`)
      to.write(head)
      to.pipe(socket)
      socket.pipe(to)
    })
    to.on('error', () => socket.destroy())
    socket.on('error', () => to.destroy())
  })
  server.listen(443, '127.0.0.1')
} else if (side === 'private') {
  https.createServer(tls(), (request, response) => {
    const person = people[request.socket.remoteAddress]
    delete request.headers['tailscale-user-login']
    void forward(request, response, person ? { 'tailscale-user-login': person } : {})
  }).listen(443, '127.0.0.2')
} else {
  http.createServer((request, response) => void forward(request, response, {})).listen(8081, '127.0.0.1')
}
