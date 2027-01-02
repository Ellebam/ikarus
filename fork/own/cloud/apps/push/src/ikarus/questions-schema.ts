/** Which phone was told of which question, and which computer lists it. No words of a question stand here. */
export const QUESTIONS_SCHEMA = `
CREATE TABLE IF NOT EXISTS ikarus_question_notices (
  question_id TEXT NOT NULL,
  phone TEXT NOT NULL,
  host_fingerprint TEXT NOT NULL,
  registration_id TEXT NOT NULL,
  epoch TEXT NOT NULL,
  batch_id TEXT NOT NULL,
  sent_at BIGINT,
  taken_at BIGINT,
  PRIMARY KEY(question_id, phone)
);
CREATE INDEX IF NOT EXISTS ikarus_question_notices_batch ON ikarus_question_notices(batch_id);
CREATE TABLE IF NOT EXISTS ikarus_question_reports (
  question_id TEXT NOT NULL,
  host_fingerprint TEXT NOT NULL,
  listed_at BIGINT NOT NULL,
  left_at BIGINT,
  PRIMARY KEY(question_id, host_fingerprint)
);
CREATE INDEX IF NOT EXISTS ikarus_question_reports_host ON ikarus_question_reports(host_fingerprint);
`
