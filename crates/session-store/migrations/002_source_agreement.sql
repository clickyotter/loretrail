-- Expose a single card per session. A deterministic display row does not make
-- contradictory live copies authoritative. Require agreement before using a
-- message as evidence or offering local clean-up. Keep raw slots for rescanning.
DROP VIEW current_observations;
CREATE VIEW current_observations AS
SELECT o.slot, o.source_id, o.sid, o.project, o.agent, o.name, o.stamp, o.parser,
       o.rules, o.checkpoint, o.head, o.signals, o.updated, o.quality, o.title,
       o.native_archive, o.category, o.duplicate_hash, o.parent, o.content_bytes,
       o.cached_at,
       (o.stale OR EXISTS (
            SELECT 1 FROM observations peer
            WHERE peer.sid=o.sid AND peer.stale=0 AND peer.slot<>o.slot
              AND (peer.native_archive<>o.native_archive OR
                   json_extract(peer.head,'$.revision')<>json_extract(o.head,'$.revision'))
       )) AS stale
FROM observations o
WHERE o.slot=(SELECT i.slot FROM observations i WHERE i.sid=o.sid
              ORDER BY i.stale,i.updated DESC,i.quality DESC,i.slot LIMIT 1);
DELETE FROM approvals;
PRAGMA user_version=2;
