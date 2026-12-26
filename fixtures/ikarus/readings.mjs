import assert from 'node:assert/strict';
import {execFileSync, spawn} from 'node:child_process';
import {once} from 'node:events';
import {readFileSync, writeFileSync} from 'node:fs';
import {totalmem} from 'node:os';
import {join} from 'node:path';
import {setTimeout as delay} from 'node:timers/promises';
import {LiveState} from '../../host/ikarus/live-state.mjs';
import {viewer} from './viewer.mjs';

const [binary, directory] = process.argv.slice(2);
const env = {HOME: process.env.HOME, IKARUS_HOST: 'pine', IKARUS_PUBLISH_DIR: directory};
const file = join(directory, 'pine.json'), inventory = join(env.HOME, 'inventory.json');
writeFileSync(inventory, JSON.stringify({worktrees: [], runs: [], messages: []}));
execFileSync(binary, ['collect', '--recording', inventory], {env});
const first = JSON.parse(readFileSync(file));
const {revision, resources} = first.host;
const version = execFileSync(binary, ['--version'], {env, encoding: 'utf8'});
if (process.env.IKARUS_TEST_REVISION) assert.equal(revision, process.env.IKARUS_TEST_REVISION);
// A short build override identifies the display version only.
if (/dirty|unknown/.test(version) || process.env.IKARUS_TEST_REVISION === 'unreleased') assert.equal(revision, 'unreleased');
else {
  assert.match(revision, /^[a-f0-9]{40}$/);
  assert(version.includes('(' + revision.slice(0, 7)));
}
assert.deepEqual(Object.keys(resources).sort(), ['cpuPercent', 'load', 'memoryTotal', 'memoryUsed']);
assert.equal(resources.cpuPercent, null);
assert.equal(resources.memoryTotal, totalmem());
assert(Number.isSafeInteger(resources.memoryUsed) && resources.memoryUsed >= 0 && resources.memoryUsed <= resources.memoryTotal);
assert.equal(resources.load.length, 3);
assert(resources.load.every(n => Number.isFinite(n) && n >= 0));

// A collector without readings and a late snapshot must both leave the numbers unknown.
for (const id of ['oak', 'elm']) {
  const host = {...first.host, id};
  if (id === 'oak') delete host.resources;
  else host.sampledAt = new Date(Date.now() - 60000).toISOString();
  writeFileSync(join(directory, id + '.json'), JSON.stringify({...first, host, contexts: []}));
}
const config = {}, view = await viewer(directory, new LiveState({host: 'pine', senders: ['oak', 'elm']}), config);
const hosts = async () => (await (await fetch(config.origin + '/api/state')).json()).hosts;
try {
  await view.sync();
  const [missing, old, current] = await hosts();
  assert.equal(old.status, 'unavailable');
  for (const host of [missing, old]) assert.deepEqual(host.resources, {cpuPercent: null, memoryUsed: null, memoryTotal: null, load: []});
  assert.deepEqual(current.resources, resources);
  const collector = spawn(binary, ['collect', '--continuous'], {env, stdio: 'inherit'});
  const ended = once(collector, 'exit');
  try {
    const end = Date.now() + 30000;
    for (;;) {
      const host = (await hosts()).find(h => h.id === 'pine');
      if (host.sampledAt !== current.sampledAt && Number.isFinite(host.resources?.cpuPercent)) {
        assert.equal(host.revision, revision);
        assert(host.resources.cpuPercent >= 0 && host.resources.cpuPercent <= 100);
        break;
      }
      assert(Date.now() < end, 'no processor reading from the continuous collector');
      await delay(100);
    }
  } finally { collector.kill(); await ended; }
} finally { await view.stop(); }
