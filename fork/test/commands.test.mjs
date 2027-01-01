// The docs page shows the same list that the container asks: node --test fork/test/commands.test.mjs
import assert from 'node:assert/strict'
import { execFileSync } from 'node:child_process'
import fs from 'node:fs'
import { test } from 'node:test'

test('the page about the commands is the list that was asked', () => {
  const list = execFileSync(process.execPath, [new URL('../linux/commands.mjs', import.meta.url).pathname], { encoding: 'utf8' })
  const page = fs.readFileSync(new URL('../../docs/app-commands.md', import.meta.url), 'utf8')
  assert.ok(page.endsWith(`\n\n${list}`), 'docs/app-commands.md is old, put the output of node fork/linux/commands.mjs at its end')
})
