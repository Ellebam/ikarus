import assert from 'node:assert/strict';
import {execFileSync, spawn, spawnSync} from 'node:child_process';
import {once} from 'node:events';
import {mkdirSync, readFileSync, writeFileSync} from 'node:fs';
import {join} from 'node:path';
import {createInterface} from 'node:readline';
import {setTimeout as delay} from 'node:timers/promises';

const [binary, directory] = process.argv.slice(2), home = process.env.HOME;
const plots = join(home, '.config/ikarus/overlay/plots'), inventory = join(home, 'inventory.json');
const planet = (key, name) => {
  mkdirSync(join(plots, key), {recursive: true, mode: 0o700});
  writeFileSync(join(plots, key, 'plot.toml'), `[plot]\nbase = "freeform"\n${name ? `display-name = ${JSON.stringify(name)}\n` : ''}\n[target]\ntasks = "manual"\n`);
};
planet('garden', 'The Garden');
planet('shed');
writeFileSync(inventory, JSON.stringify({worktrees: [], runs: [], messages: []}), {mode: 0o600});
const read = host => JSON.parse(readFileSync(join(directory, host + '.json')));
// The computer of the viewer reads its own planet files. The other one sends its names over the receiver.
const collect = () => {
  const {status, stderr} = spawnSync(binary, ['collect', '--recording', inventory], {env: {HOME: home, IKARUS_HOST: 'pine', IKARUS_PUBLISH_DIR: directory}, encoding: 'utf8'});
  assert.equal(status, 0, stderr);
  return stderr;
};
const receive = planets => {
  const value = read('pine');
  value.host = {...value.host, id: 'ash', planets};
  value.sequence += 1000;
  for (const key of ['sessions', 'contexts', 'events']) value[key] = [];
  execFileSync(binary, ['receive', directory, 'ash'], {input: JSON.stringify(value), env: {HOME: home, SSH_ORIGINAL_COMMAND: 'snapshot'}});
};
collect();
// The planet of this project ships with its name.
assert.deepEqual(read('pine').host.planets, {garden: 'The Garden', slopmeister: 'Ikarus'});
receive({garden: 'Old Garden', yard: 'Yard', Wrong: 'x', pond: ' x'});
assert.deepEqual(read('ash').host.planets, {garden: 'Old Garden', yard: 'Yard'});

const child = spawn(binary, ['serve', 'ikarus', '--port', '0'], {env: {HOME: home, IKARUS_HOST: 'pine', IKARUS_SENDERS: 'ash', IKARUS_STATE_DIR: directory,
  IKARUS_PLANETS: '{"garden":"Set Garden","hill":"Hill"}'}, stdio: ['ignore', 'pipe', 'pipe']});
let log = '';
child.stderr.on('data', part => { log += part; });
try {
  const [line] = await once(createInterface({input: child.stdout}), 'line'), origin = line.split(' ').at(-1);
  const get = async path => (await fetch(origin + path)).json();
  const wait = async good => { for (let n = 0; n < 60; n++) { if (good(await get('/api/config'))) return; await delay(100); } assert.fail(JSON.stringify(await get('/api/config'))); };
  const shown = {garden: 'The Garden', hill: 'Hill', slopmeister: 'Ikarus', yard: 'Yard'};
  const first = await get('/api/config');
  assert.deepEqual(first.planets, shown);
  assert.equal(first.planetClashes.length, 2);
  assert.match(first.planetClashes[0], /"The Garden" in pine and "Old Garden" in ash/);
  assert.match(first.planetClashes[1], /"The Garden" in pine and "Set Garden" in IKARUS_PLANETS/);
  // The newest snapshot comes from the one computer and then from the other. The name stays.
  for (let n = 0; n < 4; n++) {
    if (n % 2) collect(); else receive({garden: 'Old Garden', yard: 'Yard'});
    const {sequence} = read(n % 2 ? 'pine' : 'ash');
    await delay(700);
    assert.deepEqual((await get('/api/config')).planets, shown, `round ${n}, sequence ${sequence}`);
  }
  assert(!JSON.stringify(await get('/api/state')).includes('planets'));
  assert.equal(log.match(/in ash/g).length, 1, log);
  // An older sender sends no names, and then only the other sources count. A changed name shows without a restart.
  receive();
  planet('garden', 'New Garden');
  collect();
  await wait(config => config.planets.garden === 'New Garden' && !config.planets.yard && config.planetClashes.length === 1);
  // A file that nobody can read takes no snapshot down.
  writeFileSync(join(plots, 'garden/plot.toml'), 'broken');
  assert.equal(collect().match(/Cannot read the display names of the planets: planet "garden"/g)?.length, 1);
  assert.equal(read('pine').host.planets, undefined);
} finally { child.kill(); }
