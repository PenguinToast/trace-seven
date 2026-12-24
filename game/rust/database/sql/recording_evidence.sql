-- Fixed-order manifest over the exact original rows and sealed replacements.
-- Hash large fields before sorting. Include empty records, SQL nulls and forks.
-- PostgreSQL binary row encoding is used only within the same server version.
SELECT encode(sha256(record_send(ROW(
 (SELECT sha256(string_agg(sha256(record_send(ROW(id,c,r,data))), ''::bytea ORDER BY id COLLATE "C")) FROM matches),
 (SELECT sha256(string_agg(sha256(record_send(ROW(id,data))), ''::bytea ORDER BY id COLLATE "C")) FROM rooms),
 (SELECT sha256(string_agg(sha256(record_send(ROW(id,rev,parent,side,key,reported,sha256(frame)))), ''::bytea ORDER BY id COLLATE "C",rev)) FROM steps),
 (SELECT sha256(string_agg(sha256(record_send(ROW(id,rev,turn,phase,label,memory,memory_rev))), ''::bytea ORDER BY id COLLATE "C",rev)) FROM decisions),
 (SELECT sha256(string_agg(sha256(record_send(ROW(match_id,author,definition))), ''::bytea ORDER BY match_id COLLATE "C")) FROM puzzle_snapshots),
 (SELECT sha256(string_agg(sha256(record_send(ROW(kind,id,metadata,sha256(payload)))), ''::bytea ORDER BY kind COLLATE "C",id COLLATE "C")) FROM native_archives),
 (SELECT sha256(secret) FROM choice_signing WHERE id)
))), 'hex')
