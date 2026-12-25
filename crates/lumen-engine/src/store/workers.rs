use std::{
    sync::{Arc, mpsc},
    thread,
};

use rusqlite::{Connection, OpenFlags, Result};
use tokio::sync::oneshot;

use super::Store;

type Work = Box<dyn FnOnce(&Connection) + Send>;

#[derive(Clone, Copy)]
pub(super) enum Reader {
    History,
    Search,
}

pub(super) enum Job {
    Batch(Work),
    Query(Reader, Work),
    Barrier(Work),
}

impl Store {
    /// A flush must acknowledge the commit, and a checkpoint must run outside a transaction.
    pub(super) async fn barrier(&self, f: fn(&Connection) -> Result<()>) -> Result<()> {
        let (tx, rx) = oneshot::channel();
        let _ = self.tx.send(Job::Barrier(Box::new(move |db| {
            let _ = tx.send(f(db));
        })));
        rx.await.unwrap_or(Err(rusqlite::Error::InvalidQuery))
    }

    pub(super) async fn query<T: Send + 'static>(
        &self,
        reader: Reader,
        f: impl FnOnce(&Connection) -> Result<T> + Send + 'static,
    ) -> Result<T> {
        let (tx, rx) = oneshot::channel();
        // Dropping the future cancels only its own search, even if the reader has moved on.
        let live = matches!(reader, Reader::Search).then(|| Arc::new(()));
        let cancel = live.as_ref().map(Arc::downgrade);
        let work = Box::new(move |db: &Connection| {
            if tx.is_closed() {
                return;
            }
            if let Some(token) = cancel {
                db.progress_handler(2000, Some(move || token.strong_count() == 0));
            }
            // Both statements in entries_before must use the same WAL snapshot.
            let result = db.unchecked_transaction().and_then(|snapshot| f(&snapshot));
            if matches!(reader, Reader::Search) {
                db.progress_handler(0, None::<fn() -> bool>);
            }
            let _ = tx.send(result);
        });
        let _ = self.tx.send(Job::Query(reader, work));
        rx.await.unwrap_or(Err(rusqlite::Error::InvalidQuery))
    }
}

// In-memory and temporary stores have no file to reopen. Keep the serial path
// there, and if the OS cannot provide another connection or thread.
fn start_reader(db: &Connection, name: &str) -> Option<mpsc::Sender<Work>> {
    let path = db.path().filter(|p| !p.is_empty())?;
    let open = || -> Result<Connection> {
        let reader =
            Connection::open_with_flags(path, OpenFlags::SQLITE_OPEN_READ_ONLY | OpenFlags::SQLITE_OPEN_NO_MUTEX)?;
        reader.execute_batch("PRAGMA query_only=ON; PRAGMA cache_size=-512;")?;
        Ok(reader)
    };
    let reader = open().map_err(|e| eprintln!("lumen-engine: {name}: {e}")).ok()?;
    let (tx, rx) = mpsc::channel::<Work>();
    thread::Builder::new()
        .name(name.into())
        .stack_size(256 * 1024)
        .spawn(move || {
            for work in rx {
                work(&reader);
            }
        })
        .map_err(|e| eprintln!("lumen-engine: {name}: {e}"))
        .ok()?;
    Some(tx)
}

pub(super) fn start(db: Connection) -> mpsc::Sender<Job> {
    let (tx, rx) = mpsc::channel();
    thread::Builder::new()
        .name("lumen-store".into())
        .stack_size(256 * 1024)
        .spawn(move || {
            let history = start_reader(&db, "lumen-history");
            let search = start_reader(&db, "lumen-search");
            let mut pending = None;
            while let Some(job) = pending.take().or_else(|| rx.recv().ok()) {
                match job {
                    Job::Batch(first) => {
                        let in_tx = db.execute_batch("BEGIN").is_ok();
                        first(&db);
                        // Stop at a query or barrier so its preceding writes are visible.
                        for _ in 1..512 {
                            match rx.try_recv() {
                                Ok(Job::Batch(work)) => work(&db),
                                Ok(other) => {
                                    pending = Some(other);
                                    break;
                                }
                                Err(_) => break,
                            }
                        }
                        if in_tx && let Err(e) = db.execute_batch("COMMIT") {
                            eprintln!("lumen-engine: store: commit: {e}");
                            let _ = db.execute_batch("ROLLBACK");
                            // Do not report success or return a stale page for this batch.
                            pending = None;
                        }
                    }
                    Job::Barrier(work) => work(&db),
                    Job::Query(reader, work) => {
                        let queue = match reader {
                            Reader::History => &history,
                            Reader::Search => &search,
                        };
                        match queue {
                            Some(queue) => {
                                if let Err(e) = queue.send(work) {
                                    (e.0)(&db);
                                }
                            }
                            None => work(&db),
                        }
                    }
                }
            }
        })
        .expect("start the store's thread");
    tx
}

#[cfg(test)]
mod tests;
