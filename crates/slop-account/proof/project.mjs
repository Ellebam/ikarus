// Stands for our project at Supabase in the proof. People, codes, keys and passes are made up for
// one run. It answers as the public source of Supabase Auth does, and writes down what it was asked.
// `fault` in the folder of the run tells it what to get wrong.
import { createHmac, generateKeyPairSync, randomInt, randomUUID, sign } from 'node:crypto'
import { appendFileSync, existsSync, readFileSync, writeFileSync } from 'node:fs'
import https from 'node:https'

const RUN = '/t/run'
const ISSUER = 'https://project.ikarus.test/auth/v1'
const pair = () => generateKeyPairSync('ec', { namedCurve: 'P-256' })
const [own, other] = [pair(), pair()]
const jwks = JSON.stringify({ keys: [{ ...own.publicKey.export({ format: 'jwk' }), kid: 'key-1', alg: 'ES256', use: 'sig' }] })
const people = JSON.parse(readFileSync(`${RUN}/people.json`, 'utf8'))
const codes = new Map()
const sessions = new Map()

const word = (value) => Buffer.from(typeof value === 'string' ? value : JSON.stringify(value)).toString('base64url')
function pass(number, fault) {
  const now = Math.floor(Date.now() / 1000)
  const head = { alg: 'ES256', typ: 'JWT', kid: 'key-1' }
  const claims = { iss: ISSUER, aud: 'authenticated', sub: number, iat: now, exp: now + 3600, role: 'authenticated', session_id: randomUUID() }
  let key = own.privateKey
  if (fault === 'issuer') claims.iss = 'https://other.ikarus.test/auth/v1'
  if (fault === 'audience') claims.aud = 'anon'
  if (fault === 'key') key = other.privateKey
  if (fault === 'unknown-key') head.kid = 'key-2'
  if (fault === 'old') claims.exp = now - 1
  if (fault === 'endless') delete claims.exp
  if (fault === 'nobody') claims.sub = ''
  if (fault === 'unsigned') return `${word({ ...head, alg: 'none' })}.${word(claims)}.`
  if (fault === 'public-key-as-secret') {
    const text = `${word({ ...head, alg: 'HS256' })}.${word(claims)}`
    return `${text}.${createHmac('sha256', jwks).update(text).digest('base64url')}`
  }
  const text = `${word(head)}.${word(claims)}`
  const made = `${text}.${sign('sha256', Buffer.from(text), { key, dsaEncoding: 'ieee-p1363' }).toString('base64url')}`
  return fault === 'changed' ? made.replace(word(claims), word({ ...claims, sub: people['ben@mail.ikarus.test'] })) : made
}

const answers = {
  'POST /auth/v1/otp'({ email, create_user: make }) {
    if (!people[email]) {
      if (make === false) return [422, { code: 422, error_code: 'otp_disabled' }]
      people[email] = randomUUID()
    }
    const code = String(randomInt(1e6)).padStart(6, '0')
    codes.set(email, code)
    writeFileSync(`${RUN}/mail-${email}`, code)
    return [200, {}]
  },
  'POST /auth/v1/verify'({ type, email, token }, _, fault) {
    if (type !== 'email' || !token || codes.get(email) !== token) return [403, { code: 403, error_code: 'otp_expired' }]
    codes.delete(email)
    const made = pass(people[email], fault)
    sessions.set(made, people[email])
    return [200, { access_token: made, token_type: 'bearer', refresh_token: randomUUID(), user: { id: people['ben@mail.ikarus.test'], email } }]
  },
  'GET /auth/v1/.well-known/jwks.json': () => [200, JSON.parse(jwks)],
  'POST /auth/v1/logout?scope=global'(_, bearer) {
    const number = sessions.get(bearer)
    if (!number) return [403, { code: 403, error_code: 'session_not_found' }]
    for (const [each, whose] of sessions) if (whose === number) sessions.delete(each)
    return [204]
  }
}

/** Answers that no good project gives. Those with `keys` stand for its keys, the others for a pass. */
const json = (response, body, headers = {}) => response.writeHead(200, { 'content-type': 'application/json', ...headers }).end(typeof body === 'string' ? body : JSON.stringify(body))
const twin = (kid) => ({ ...other.publicKey.export({ format: 'jwk' }), kid, alg: 'ES256', use: 'sig' })
const odd = {
  'no json': (response) => json(response, '<html>'),
  'nothing': (response) => json(response, ''),
  'a list': (response) => json(response, []),
  'a number as pass': (response) => json(response, { access_token: 7 }),
  'a pass with a line break': (response) => json(response, { access_token: 'aaa.bbb.ccc\r\nx-evil: 1' }),
  'an endless pass': (response) => json(response, { access_token: 'a'.repeat(60_000) }),
  'a huge answer': (response) => json(response, { access_token: 'a'.repeat(5_000_000) }),
  'a huge header': (response) => json(response, {}, { 'x-evil': 'a'.repeat(300_000) }),
  'an answer without a body': (response) => response.writeHead(204).end(),
  'a cut answer': (response) => { response.writeHead(200, { 'content-length': 1000 }).write('{"access_token":"'); setTimeout(() => response.destroy(), 100) },
  'an answer in drops': (response) => { response.writeHead(200).write('{'); const drops = setInterval(() => response.write(' '), 500); response.on('close', () => clearInterval(drops)) },
  'keys: two with one name': (response) => json(response, { keys: [...JSON.parse(jwks).keys, twin('key-1')] }),
  'keys: none': (response) => json(response, { keys: [] }),
  'keys: no keys at all': (response) => json(response, { keys: [{}, 7] }),
  'keys: too many': (response) => json(response, { keys: Array.from({ length: 5000 }, (_, n) => twin(`key-${n}`)) })
}

https.createServer({ key: readFileSync(`${RUN}/tls.key`), cert: readFileSync(`${RUN}/tls.crt`) }, async (request, response) => {
  let body = ''
  try { for await (const part of request) body += part } catch { return /* The service was killed in this very call. */ }
  const fault = existsSync(`${RUN}/fault`) ? readFileSync(`${RUN}/fault`, 'utf8') : ''
  const call = `${request.method} ${request.url}`
  const bearer = request.headers.authorization?.replace('Bearer ', '')
  const ask = body ? JSON.parse(body) : {}
  const answer = () => {
    if (fault === 'broken') return [502, {}]
    if (request.headers.apikey !== 'sb_publishable_made_up') return [401, {}]
    return answers[call]?.(ask, bearer, fault) ?? [404, {}]
  }
  const [status, back] = fault === 'silent' ? [0] : fault === 'elsewhere' ? [302, {}] : answer()
  appendFileSync(`${RUN}/project.jsonl`, JSON.stringify({ at: Date.now(), call, ask, bearer, status, answer: back, left: sessions.size }) + '\n')
  if (!status) return
  if (odd[fault] && call.endsWith(fault.startsWith('keys') ? '/jwks.json' : '/verify')) return odd[fault](response)
  const more = status === 302 ? { location: `https://login.ikarus.test${request.url}` } : {}
  response.writeHead(status, { 'content-type': 'application/json', ...more }).end(back && JSON.stringify(back))
}).on('tlsClientError', () => {}).listen(443, '127.0.0.3')
