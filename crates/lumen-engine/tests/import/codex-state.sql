-- Codex's state (state_5.sqlite), as its columns are named; made-up rows only.
CREATE TABLE threads(id TEXT PRIMARY KEY, rollout_path TEXT, created_at INTEGER, updated_at INTEGER, cwd TEXT, title TEXT, model TEXT, archived INTEGER, created_at_ms INTEGER, updated_at_ms INTEGER);
INSERT INTO threads VALUES('7b0c0de0-0000-4000-8000-00000000db01','@HOME@/.codex/sessions/2026/11/29/rollout-gone.jsonl',0,0,'@HOME@/code/site','Speed up the site build','gpt-6',0,1796000000000,1796000090000);
INSERT INTO threads VALUES('7b0c0de0-0000-4000-8000-00000000db02',NULL,0,0,'@HOME@/code/site','No items here','gpt-6',0,1796000000000,1796000000000);
