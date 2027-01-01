CREATE TABLE IF NOT EXISTS accounts (
  id TEXT PRIMARY KEY,
  allowed INTEGER NOT NULL,
  since INTEGER NOT NULL
) STRICT;

-- What leads to an account. An empty issuer is the private network. Else it is a sign-in service,
-- and the name is the number of the person there.
CREATE TABLE IF NOT EXISTS names (
  issuer TEXT NOT NULL,
  name TEXT NOT NULL,
  account TEXT NOT NULL REFERENCES accounts,
  since INTEGER NOT NULL,
  PRIMARY KEY (issuer, name)
) STRICT, WITHOUT ROWID;
CREATE INDEX IF NOT EXISTS names_account ON names (account);

CREATE TABLE IF NOT EXISTS requests (
  id TEXT PRIMARY KEY,
  claim BLOB NOT NULL,
  user_code TEXT NOT NULL UNIQUE,
  challenge TEXT NOT NULL,
  state TEXT NOT NULL,
  nonce TEXT NOT NULL,
  profile TEXT NOT NULL,
  label TEXT NOT NULL,
  platform TEXT NOT NULL,
  address TEXT NOT NULL,
  created INTEGER NOT NULL,
  expires INTEGER NOT NULL,
  status TEXT NOT NULL CHECK (status IN ('pending', 'approved', 'denied', 'claimed', 'closed')),
  account TEXT REFERENCES accounts,
  code BLOB UNIQUE,
  code_expires INTEGER
) STRICT;
CREATE INDEX IF NOT EXISTS requests_address ON requests (address, expires);
CREATE INDEX IF NOT EXISTS requests_expires ON requests (expires);

-- `pair` counts the renewals. `parent` is the pair that was renewed into it at `renewed`.
-- `used` says that the newest pair was shown in any call, which ends the grace of its parent.
CREATE TABLE IF NOT EXISTS signins (
  id TEXT PRIMARY KEY,
  account TEXT NOT NULL REFERENCES accounts,
  -- The installation and its profile, as Orca names them.
  machine TEXT,
  profile TEXT NOT NULL,
  computer_key TEXT,
  label TEXT NOT NULL,
  created INTEGER NOT NULL,
  pair INTEGER NOT NULL,
  parent INTEGER,
  renewed INTEGER,
  used INTEGER NOT NULL
) STRICT;
CREATE INDEX IF NOT EXISTS signins_account ON signins (account, machine);

-- A trap is a pass that was replaced before anybody used it. Only a thief can still show it.
CREATE TABLE IF NOT EXISTS passes (
  hash BLOB PRIMARY KEY,
  signin TEXT NOT NULL REFERENCES signins ON DELETE CASCADE,
  kind TEXT NOT NULL CHECK (kind IN ('access', 'refresh')),
  pair INTEGER NOT NULL,
  trap INTEGER NOT NULL DEFAULT 0,
  expires INTEGER NOT NULL
) STRICT, WITHOUT ROWID;
CREATE INDEX IF NOT EXISTS passes_signin ON passes (signin, pair);
CREATE INDEX IF NOT EXISTS passes_expires ON passes (expires);
