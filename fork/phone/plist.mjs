// Reads and writes the lists of facts of an app, on a Mac and on Linux.
import { execFileSync } from 'node:child_process'

const python = (program, input) => execFileSync('python3', ['-I', '-c', program], { input: JSON.stringify(input), encoding: 'utf8', maxBuffer: 1e8 })

/** The contents of the files, in the same order. */
export const readPlists = (files) =>
  JSON.parse(python('import json, plistlib, sys\nprint(json.dumps([plistlib.load(open(f, "rb")) for f in json.load(sys.stdin)], default=str))', files))

/** Writes each [file, content] in the packed form that a finished app has. */
export const writePlists = (entries) =>
  python('import json, plistlib, sys\nfor f, c in json.load(sys.stdin): plistlib.dump(c, open(f, "wb"), fmt=plistlib.FMT_BINARY)', entries)
