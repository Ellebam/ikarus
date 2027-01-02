// Reads every text out of the packed code of the finished phone app, also the languages that lie packed inside it.
import { gunzipSync } from 'node:zlib'

const HEADER = 128
// One entry for each function stands before the texts, and its length is not written in the file.
const FUNCTION_ENTRY = [12, 16]

/** The table of texts of Hermes: length and place of each one. Nothing when the file is built in another way. */
function table(code) {
  const number = (at) => code.readUInt32LE(at)
  if (code.length < HEADER || code.readUInt32LE(0) !== 0x03bc1fc6) return null
  const [functions, kinds, names, count, long, size] = [40, 44, 48, 52, 56, 60].map(number)
  for (const entry of FUNCTION_ENTRY) {
    const short = HEADER + functions * entry + kinds * 4 + names * 4
    const far = short + count * 4
    const store = far + long * 8
    if (store + size > code.length) continue
    const texts = []
    let end = 0
    for (let index = 0; index < count; index += 1) {
      const packed = number(short + index * 4)
      const wide = packed & 1
      let place = (packed >>> 1) & 0x7fffff
      let length = packed >>> 24
      if (length === 255) {
        if (place >= long) break
        ;[place, length] = [number(far + place * 8), number(far + place * 8 + 4)]
      }
      const stop = place + length * (wide ? 2 : 1)
      if (stop > size) break
      end = Math.max(end, stop)
      texts.push(code.toString(wide ? 'utf16le' : 'latin1', store + place, store + stop))
    }
    // Only the right length reads every text and ends exactly where the store ends.
    if (texts.length === count && end === size) return texts
  }
  return null
}

const said = (value) => (typeof value === 'string' ? [value] : value && typeof value === 'object' ? Object.values(value).flatMap(said) : [])

/** All texts and the number of packed languages, or null when the code cannot be read. */
export function readTexts(code) {
  const texts = table(code)
  if (!texts) return null
  const packed = texts.filter((text) => text.startsWith('H4sI')).map((text) => gunzipSync(Buffer.from(text, 'base64')).toString('utf8'))
  const languages = packed.filter((text) => text.startsWith('{'))
  return { texts: [...texts, ...packed.filter((text) => !text.startsWith('{')), ...languages.flatMap((text) => said(JSON.parse(text)))], languages: languages.length }
}
