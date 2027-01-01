CREATE TABLE IF NOT EXISTS tasks (
  id TEXT PRIMARY KEY,
  title TEXT NOT NULL,
  status TEXT NOT NULL DEFAULT 'todo' CHECK (status IN ('todo', 'done')),
  target_date TEXT,
  priority INTEGER NOT NULL DEFAULT 2 CHECK (priority IN (1, 2, 3)),
  weight INTEGER NOT NULL DEFAULT 1 CHECK (weight IN (1, 2, 3)),
  tags TEXT NOT NULL DEFAULT '[]',
  repeat_days TEXT NOT NULL DEFAULT '[]',
  memo TEXT NOT NULL DEFAULT '',
  sort_order INTEGER NOT NULL DEFAULT 0,
  created_at TEXT NOT NULL,
  completed_at TEXT,
  updated_at TEXT NOT NULL
);

CREATE INDEX IF NOT EXISTS idx_tasks_status ON tasks(status);
CREATE INDEX IF NOT EXISTS idx_tasks_target_date ON tasks(target_date);
CREATE INDEX IF NOT EXISTS idx_tasks_completed_at ON tasks(completed_at);

CREATE TABLE IF NOT EXISTS calendar_events (
  id TEXT PRIMARY KEY,
  title TEXT NOT NULL,
  description TEXT NOT NULL DEFAULT '',
  location TEXT NOT NULL DEFAULT '',
  start_at TEXT NOT NULL,
  end_at TEXT,
  all_day INTEGER NOT NULL DEFAULT 0,
  color TEXT NOT NULL DEFAULT '#58a6ff',
  lark_event_id TEXT,
  lark_calendar_id TEXT,
  source TEXT NOT NULL DEFAULT 'local',
  created_at TEXT NOT NULL,
  updated_at TEXT NOT NULL
);

CREATE INDEX IF NOT EXISTS idx_calendar_start ON calendar_events(start_at);
CREATE INDEX IF NOT EXISTS idx_calendar_lark_id ON calendar_events(lark_event_id);

CREATE TABLE IF NOT EXISTS guild_saves (
  slot INTEGER PRIMARY KEY CHECK (slot IN (1, 2)),
  guild_name TEXT NOT NULL DEFAULT '',
  year INTEGER NOT NULL DEFAULT 1,
  month INTEGER NOT NULL DEFAULT 1,
  cash INTEGER NOT NULL DEFAULT 0,
  rank INTEGER NOT NULL DEFAULT 12,
  data TEXT NOT NULL,
  updated_at TEXT NOT NULL
);
