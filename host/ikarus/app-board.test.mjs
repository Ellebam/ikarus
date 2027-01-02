// The app answers the real board program: the files of fork/own send each kind of question, and the board says what it stored.
import assert from 'node:assert/strict';
import {readFileSync} from 'node:fs';
import {mkdtemp, rm, writeFile} from 'node:fs/promises';
import http from 'node:http';
import {once} from 'node:events';
import {registerHooks, stripTypeScriptTypes} from 'node:module';
import {tmpdir} from 'node:os';
import {join} from 'node:path';
import test from 'node:test';
import {operatorProxy, startBoard} from './real-board.fixture.mjs';

// The files stand in the source of Orca, where a name has no ending.
registerHooks({
  resolve: (name, context, next) => next(context.parentURL?.endsWith('.ts') && name.startsWith('.') ? `${name}.ts` : name, context),
  load: (url, context, next) => url.endsWith('.ts')
    ? {format: 'module', shortCircuit: true, source: stripTypeScriptTypes(readFileSync(new URL(url), 'utf8'), {mode: 'transform'})}
    : next(url, context),
});
const own = '../../fork/own/src/';
const {answerForm} = await import(`${own}shared/ikarus/board-answer.ts`);
const {APP_SENDER, boardAddress, openBoard} = await import(`${own}main/ikarus/board.ts`);
const {boardPage} = await import(`${own}main/ikarus/board-page.ts`);
const {boardPicture} = await import(`${own}main/ikarus/board-picture.ts`);

const QUESTIONS = {
  one: {title: 'Which day?', options: ['Tuesday', 'Thursday']},
  both: {title: 'Which colour?', options: ['Blue', 'Green']},
  words: {title: 'Which place?', options: ['North', 'South']},
  many: {title: 'Which hosts?', options: ['a', 'b', 'c'], input: {type: 'multiple'}},
  rank: {title: 'Which order?', options: ['docs', 'tests', 'code'], input: {type: 'rank'}},
  text: {title: 'Which name?'},
  number: {title: 'How many?', input: {type: 'number', min: 1, max: 9}},
  numberNote: {title: 'How many more?', input: {type: 'number', min: 1, max: 9}},
  range: {title: 'From where to where?', input: {type: 'range', min: 10, max: 20}},
  rangeNote: {title: 'From when to when?', input: {type: 'range', min: 10, max: 20}},
  approval: {title: 'One more end review?', actions: [{kind: 'review', target: {task: 'one', stage: 'end', used: 2}}]},
  approvalNote: {title: 'One more plan review?', actions: [{kind: 'review', target: {task: 'two', stage: 'plan', used: 2}}]},
};
const WORDS = 'Ä "quoted" & a=b + 100%\n\n  second line, <b>not bold</b> 🙂';

test('each kind of question arrives once and unchanged, and only the board says stored', {timeout: 120000}, async t => {
  const {call, remote} = await startBoard(t, true, {}, APP_SENDER);
  const {origin} = await operatorProxy(t, remote);
  const numbers = Object.fromEntries(Object.entries(QUESTIONS).map(([name, question]) => [name, call('post', {question}).number]));
  const board = openBoard(origin);
  const before = await board.questions();
  assert.equal(before.state, 'ready');
  assert.deepEqual(before.questions.map(q => q.number).sort((a, b) => a - b), Object.values(numbers));
  assert.ok(!JSON.stringify(before).includes('token'), 'the window does not see the token');

  const sent = {
    one: {choice: 2}, both: {choice: 1, note: WORDS}, words: {note: WORDS}, many: {picks: [3, 1]}, rank: {picks: [3, 1, 2], note: 'in this order'},
    text: {note: WORDS}, number: {value: 4}, numberNote: {note: 'not yet'}, range: {from: 11, to: 20}, rangeNote: {note: 'later'},
    approval: {action: 1}, approvalNote: {note: 'not now'},
  };
  for (const [name, draft] of Object.entries(sent)) assert.equal(await board.answer(numbers[name], draft), 'stored', name);
  const stored = Object.fromEntries(Object.entries(numbers).map(([name, number]) => [name, call(...name === 'approval' ? ['take', {number, expect: QUESTIONS.approval.actions[0]}] : ['read', {number}]).answer]));
  const {approval, approvalNote, ...others} = stored;
  for (const answer of Object.values(others)) assert.equal(answer.source, 'mac');
  // An approval is matched only with a verified source, and a note alone approves nothing.
  assert.deepEqual([approval.matched.target, approvalNote.matched, approvalNote.note], [QUESTIONS.approval.actions[0].target, null, 'not now']);
  assert.deepEqual([stored.one.choice, stored.one.option, stored.one.note], [2, 'Thursday', '']);
  assert.deepEqual([stored.both.choice, stored.both.option, stored.both.note], [1, 'Blue', WORDS]);
  assert.deepEqual([stored.words.choice, stored.words.note], [null, WORDS]);
  assert.deepEqual(stored.many.value, [1, 3]);
  assert.deepEqual([stored.rank.value, stored.rank.note], [[3, 1, 2], 'in this order']);
  assert.equal(stored.text.note, WORDS);
  assert.deepEqual([stored.number.value, stored.numberNote.value, stored.numberNote.note], [4, null, 'not yet']);
  assert.deepEqual([stored.range.value, stored.rangeNote.value, stored.rangeNote.note], [[11, 20], null, 'later']);

  assert.equal(await board.answer(numbers.one, {choice: 1}), 'taken');
  assert.equal(call('read', {number: numbers.one}).answer.choice, 2, 'the first answer stays');
  assert.deepEqual((await board.questions()).questions, []);
});

test('an answer that the board would change or refuse is not sent', {timeout: 60000}, async t => {
  const {call, origin} = await startBoard(t, false, {}, APP_SENDER);
  const number = call('post', {question: QUESTIONS.one}).number, rank = call('post', {question: QUESTIONS.rank}).number;
  const board = openBoard(origin);
  await board.questions();
  for (const [draft, outcome] of [[{}, 'incomplete'], [{note: ' \n'}, 'incomplete'], [{choice: 3}, 'incomplete'], [{choice: 0}, 'incomplete'], [{choice: '1&token=x'}, 'incomplete'], [null, 'incomplete'],
    [{choice: 1, note: 'a'.repeat(4001)}, 'too-long'], [{note: 'ä'.repeat(3900)}, 'too-long'], [{note: 'a\0b'}, 'incomplete']]) assert.equal(await board.answer(number, draft), outcome, JSON.stringify(draft)?.slice(0, 40));
  const approval = {number: 1, options: [], input: {type: 'single'}, actions: [{}, {}], approve_all: false};
  for (const action of [0, 3, '1', 'all']) assert.deepEqual(answerForm(approval, {action}, 't'), {problem: 'incomplete'}, String(action));
  assert.deepEqual(answerForm({...approval, approve_all: true}, {action: 'all'}, 't'), {form: 'token=t&action=all&note='});
  for (const picks of [[1, 2], [1, 1, 2], [1, 2, 4]]) assert.equal(await board.answer(rank, {picks}), 'incomplete');
  for (const other of [99, '1', -1, 1.5, '../remove/1', null]) assert.equal(await board.answer(other, {choice: 1}), 'gone', String(other));
  for (const one of [number, rank]) assert.equal(call('read', {number: one}).state, 'open');
  assert.equal(await board.answer(number, {choice: 1, note: '🙂'.repeat(1300)}), 'stored');
  assert.equal(call('read', {number}).answer.note, '🙂'.repeat(1300));
});

test('an agent on Linux, another person and a board that does not know the app are refused', {timeout: 60000}, async t => {
  const {call, remote} = await startBoard(t, true, {}, APP_SENDER);
  const {origin, peer} = await operatorProxy(t, remote);
  const number = call('post', {question: QUESTIONS.one}).number;
  const board = openBoard(origin);
  assert.equal((await board.questions()).state, 'ready');
  for (const mode of ['unknown-peer', 'other-login', 'funnel']) {
    peer.mode = mode;
    assert.equal(await board.answer(number, {choice: 1}), 'refused', mode);
    assert.deepEqual(await openBoard(origin).questions(), {state: 'refused', questions: []}, mode);
  }
  assert.equal(call('read', {number}).state, 'open');
  const unknown = await startBoard(t, true), door = await operatorProxy(t, unknown.remote);
  assert.deepEqual(await openBoard(door.origin).questions(), {state: 'refused', questions: []});
});

test('a broken or silent board is never a stored answer', {timeout: 60000}, async t => {
  const question = {number: 7, title: 'Which day?', options: ['a', 'b'], input: {type: 'single'}, token: 'secret'};
  let reply, posts = 0;
  const server = http.createServer((req, res) => {
    if (req.method === 'GET') return res.end(req.url === '/elsewhere' ? '{"number":7,"outcome":"stored"}' : JSON.stringify({questions: [question]}));
    posts += 1;
    req.resume().on('end', () => reply(res));
  }).listen(0, '127.0.0.1');
  await once(server, 'listening');
  t.after(() => { server.closeAllConnections(); server.close(); });
  const board = openBoard(`http://127.0.0.1:${server.address().port}`, 300);
  await board.questions();
  const replies = {
    unclear: [res => res.destroy(), () => {}, res => res.end('stored'), res => res.end('{}'), res => res.end('{"number":8,"outcome":"stored"}'), res => res.writeHead(500).end('{"number":7,"outcome":"stored"}'),
      res => res.writeHead(302, {location: '/elsewhere'}).end()],
    invalid: [res => res.writeHead(400).end('{"error":"invalid answer","number":7}')],
    removed: [res => res.end('{"number":7,"outcome":"removed"}')],
    gone: [res => res.end('{"number":7,"outcome":"gone"}')],
    stored: [res => res.end('{"number":7,"outcome":"stored"}')],
  };
  for (const [outcome, list] of Object.entries(replies)) for (reply of list) assert.equal(await board.answer(7, {choice: 1}), outcome, String(reply));
  assert.equal(posts, Object.values(replies).flat().length, 'nothing is sent a second time by itself');
  server.closeAllConnections();
  await new Promise(done => server.close(done));
  assert.deepEqual(await board.questions(), {state: 'unreachable', questions: []});
});

test('the address comes from the own file, and only a safe one counts', async t => {
  const home = await mkdtemp(join(tmpdir(), 'app-board-'));
  t.after(() => rm(home, {recursive: true}));
  assert.equal(boardAddress(home), 'http://127.0.0.1:8447');
  const write = text => writeFile(join(home, 'board.json'), text);
  for (const good of ['https://board.invalid', 'https://board.invalid:8443', 'http://127.0.0.1:9000']) {
    await write(JSON.stringify({address: good}));
    assert.equal(boardAddress(home), good);
    await write(JSON.stringify({address: `${good}/`}));
    assert.equal(boardAddress(home), good, 'the board itself names its address with a slash at the end');
  }
  for (const bad of ['{', '[]', '{}', ...['http://board.invalid', 'https://one:two@board.invalid', 'https://board.invalid/path', 'https://board.invalid/?a', 'file:///x', 'http://127.0.0.1.board.invalid', 5].map(address => JSON.stringify({address}))]) {
    await write(bad);
    assert.equal(boardAddress(home), null, bad);
  }
  assert.deepEqual(await openBoard(null).questions(), {state: 'no-address', questions: []});
});

test('the board names its page of today, and no other address counts', {timeout: 60000}, async t => {
  const local = await startBoard(t);
  assert.equal(await boardPage(local.origin), `${local.origin}/`, 'the board on this computer is the page itself');
  const {remote} = await startBoard(t, true, {}, `${APP_SENDER} https://ikarus.example.test`);
  const {origin} = await operatorProxy(t, remote);
  assert.equal(await boardPage(origin), 'https://ikarus.example.test/');
  let reply = ['text/plain', ''];
  const server = http.createServer((_, res) => { res.writeHead(200, {'content-type': reply[0]}); res.end(reply[1]); }).listen(0, '127.0.0.1');
  t.after(() => server.close());
  await once(server, 'listening');
  const at = `http://127.0.0.1:${server.address().port}`;
  for (const text of ['', 'Answer in the Star Map.\n', 'At http://ikarus.example.test/\n', 'At https://ikarus.example.test/?choice=1\n', 'At https://name@ikarus.example.test/\n', 'At javascript:alert(1)\n']) {
    reply = ['text/plain', text];
    assert.equal(await boardPage(at), null, text);
  }
  assert.equal(await boardPage(null), null);
});

test('a picture of a question comes unchanged, and only a picture', {timeout: 60000}, async t => {
  const png = 'iVBORw0KGgoAAAANSUhEUgAAAAEAAAABCAYAAAAfFcSJAAAADUlEQVR42mNkYPhfDwAChwGA60e6kgAAAABJRU5ErkJggg==';
  const {call, remote} = await startBoard(t, true, {}, APP_SENDER);
  const {origin, peer} = await operatorProxy(t, remote);
  const {number, error} = call('post', {question: {title: 'Is this page good?', options: ['Yes', 'No'], images: [png]}});
  assert.ok(number, error);
  assert.equal(await boardPicture(origin, number, 1), `data:image/png;base64,${png}`);
  for (const [one, place] of [[number, 2], [number, 5], [number + 1, 1], [0, 1], ['1/1?', 1], [`${number}`, 1], [number, '../1']]) assert.equal(await boardPicture(origin, one, place), null, `${one}, ${place}`);
  peer.mode = 'other-login';
  assert.equal(await boardPicture(origin, number, 1), null);
  assert.equal(await boardPicture(null, number, 1), null);
  let reply;
  const server = http.createServer((_, res) => res.end(JSON.stringify(reply))).listen(0, '127.0.0.1');
  t.after(() => server.close());
  await once(server, 'listening');
  const at = `http://127.0.0.1:${server.address().port}`;
  reply = {type: 'image/jpeg', data: png};
  assert.ok(await boardPicture(at, 7, 1));
  for (const place of [0, 5, 1.5, '../1']) assert.equal(await boardPicture(at, 7, place), null, `place ${place}`);
  for (reply of [{type: 'image/svg+xml', data: png}, {type: 'text/html', data: png}, {type: 'image/png', data: '<svg>'}, {type: 'image/png', data: 5}, {type: 'image/png', data: 'A'.repeat(1.5 * 1024 * 1024)}, null]) assert.equal(await boardPicture(at, 7, 1), null);
});
