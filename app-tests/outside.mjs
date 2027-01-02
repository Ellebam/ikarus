// A reporter for Vitest. It writes the errors that no test caught, because its JSON result leaves them out.
import { writeFileSync } from 'node:fs'

export default class {
  onTestRunEnd(_files, errors) {
    writeFileSync(process.env.OUTSIDE, JSON.stringify(errors.map(({ VITEST_TEST_PATH: file, message }) => ({ file, message: String(message) }))))
  }
}
