-- This schema belongs solely to the manager. No provider database is attached.
CREATE TABLE settings(name TEXT PRIMARY KEY, value TEXT NOT NULL) STRICT;
CREATE TABLE sharing(
    project TEXT NOT NULL, client TEXT NOT NULL, token_hash TEXT NOT NULL, expires INTEGER NOT NULL,
    quotes INTEGER NOT NULL, PRIMARY KEY(project,client)
) STRICT;
CREATE TABLE sources(
    id TEXT PRIMARY KEY, project TEXT NOT NULL, settings TEXT NOT NULL,
    status TEXT NOT NULL DEFAULT 'waiting', scanned_at INTEGER,
    generation INTEGER NOT NULL DEFAULT 0
) STRICT;
CREATE TABLE observations(
    slot TEXT PRIMARY KEY, source_id TEXT NOT NULL REFERENCES sources(id) ON DELETE CASCADE,
    sid TEXT NOT NULL, project TEXT NOT NULL, agent TEXT NOT NULL, name TEXT NOT NULL,
    stamp TEXT NOT NULL, parser INTEGER NOT NULL, rules INTEGER NOT NULL, checkpoint TEXT,
    stale INTEGER NOT NULL DEFAULT 0, head TEXT NOT NULL, signals TEXT NOT NULL,
    updated INTEGER NOT NULL, quality INTEGER NOT NULL, title TEXT NOT NULL,
    native_archive TEXT NOT NULL, category TEXT NOT NULL, duplicate_hash TEXT,
    parent TEXT, content_bytes INTEGER NOT NULL, cached_at INTEGER NOT NULL
) STRICT;
CREATE INDEX by_source ON observations(source_id,slot);
CREATE INDEX by_identity ON observations(sid,stale,updated DESC,quality DESC,slot);
CREATE INDEX by_time ON observations(updated DESC, sid);
CREATE INDEX by_project ON observations(project,updated DESC,sid);
CREATE INDEX by_agent ON observations(agent,updated DESC,sid);
CREATE INDEX by_parent ON observations(parent,project);
CREATE INDEX by_duplicate ON observations(project,duplicate_hash,updated,sid);
CREATE TABLE messages(
    seq INTEGER PRIMARY KEY, slot TEXT NOT NULL REFERENCES observations(slot) ON DELETE CASCADE,
    line INTEGER NOT NULL, reference TEXT NOT NULL, message TEXT NOT NULL,
    UNIQUE(slot,line)
) STRICT;
CREATE INDEX by_reference ON messages(reference);
CREATE VIRTUAL TABLE message_fts USING fts5(tokens, detail=none, tokenize='unicode61');
INSERT INTO message_fts(message_fts,rank) VALUES('secure-delete',1);
-- Independent review, version and audit records never cascade from index rebuilds.
CREATE TABLE reviews(
    sid TEXT PRIMARY KEY, project TEXT NOT NULL, state TEXT NOT NULL DEFAULT 'pending',
    class TEXT, tags TEXT NOT NULL DEFAULT '[]', revision TEXT NOT NULL, version INTEGER NOT NULL
) STRICT;
CREATE TABLE assets(
    id TEXT NOT NULL, version INTEGER NOT NULL CHECK(version>0),
    sid TEXT NOT NULL, project TEXT NOT NULL, reference TEXT NOT NULL,
    kind TEXT NOT NULL, data TEXT NOT NULL, saved_at INTEGER NOT NULL,
    PRIMARY KEY(id,version)
) STRICT;
CREATE INDEX by_asset_sid ON assets(sid,project);
CREATE INDEX by_asset_reference ON assets(reference);
CREATE INDEX by_asset_project ON assets(project,saved_at DESC,id);
CREATE VIEW latest_assets AS SELECT a.* FROM assets a WHERE version=(
    SELECT max(version) FROM assets x WHERE x.id=a.id
);
CREATE TABLE audit(
    seq INTEGER PRIMARY KEY, at INTEGER NOT NULL, action TEXT NOT NULL, subject TEXT NOT NULL,
    outcome TEXT NOT NULL, batch TEXT NOT NULL
) STRICT;
CREATE TABLE approvals(
    token_hash TEXT PRIMARY KEY, expires INTEGER NOT NULL,
    action TEXT NOT NULL, digest TEXT NOT NULL, consumed INTEGER NOT NULL DEFAULT 0
) STRICT;
INSERT INTO settings(name,value) VALUES('epoch','0');
CREATE TRIGGER epoch_obs_a AFTER INSERT ON observations BEGIN UPDATE settings SET value=value+1 WHERE name='epoch'; END;
CREATE TRIGGER epoch_obs_b AFTER UPDATE ON observations BEGIN UPDATE settings SET value=value+1 WHERE name='epoch'; END;
CREATE TRIGGER epoch_obs_c AFTER DELETE ON observations BEGIN UPDATE settings SET value=value+1 WHERE name='epoch'; END;
CREATE TRIGGER epoch_rev_a AFTER INSERT ON reviews BEGIN UPDATE settings SET value=value+1 WHERE name='epoch'; END;
CREATE TRIGGER epoch_rev_b AFTER UPDATE ON reviews BEGIN UPDATE settings SET value=value+1 WHERE name='epoch'; END;
CREATE TRIGGER epoch_assets AFTER INSERT ON assets BEGIN UPDATE settings SET value=value+1 WHERE name='epoch'; END;
-- A simultaneous original and archived copy produces one card, not two reviews.
CREATE VIEW current_observations AS SELECT o.* FROM observations o
WHERE o.slot=(SELECT i.slot FROM observations i WHERE i.sid=o.sid
              ORDER BY i.stale,i.updated DESC,i.quality DESC,i.slot LIMIT 1);
PRAGMA application_id=1095978289;
PRAGMA user_version=1;
