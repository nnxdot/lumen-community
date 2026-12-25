//! An agent program as a line protocol: lines in on standard input (from any task), lines out of
//! standard output, the last of standard error kept for a failure's log, and a stop that ends
//! the whole process tree.

use std::{
    collections::VecDeque,
    path::Path,
    sync::{Arc, Mutex},
    time::Duration,
};

use tokio::{
    io::{AsyncBufReadExt, AsyncRead, AsyncWriteExt, BufReader},
    process::Child,
    sync::mpsc,
};

use crate::proc;

#[cfg(not(windows))]
use tokio::process::ChildStdout;
#[cfg(windows)]
use tokio::net::windows::named_pipe::NamedPipeServer as ChildStdout;

// Tokio wraps Windows ChildStdio in blocking tasks. Two quiet reads per
// agent can fill the entire engine pool, preventing even DNS and startup.
// Only the engine end needs overlapped I/O. Give the child a normal,
// synchronous byte stream, already connected before it inherits the handle.
#[cfg(windows)]
async fn agent_pipe(child_reads: bool) -> std::io::Result<(ChildStdout, std::process::Stdio)> {
    use tokio::net::windows::named_pipe::ServerOptions;
    let name = format!(r"\\.\pipe\lumen-agent-{}", crate::util::random_chars(32));
    let server = ServerOptions::new()
        .first_pipe_instance(true)
        .max_instances(1)
        .reject_remote_clients(true)
        .access_inbound(!child_reads)
        .access_outbound(child_reads)
        .create(&name)?;
    let end = std::fs::OpenOptions::new().read(child_reads).write(!child_reads).open(name)?;
    server.connect().await?;
    Ok((server, end.into()))
}

/// The longest line read; a longer one is skipped (a tool result can be large, not unbounded).
const LINE_MAX: usize = 32 * 1024 * 1024;
/// Standard error kept.
const STDERR_KEEP: usize = 64 * 1024;
/// Once the program has ended, how long a read of what is left in its output may wait.
const AFTER_EXIT: Duration = Duration::from_millis(250);

pub struct AgentChild {
    io: Io,
}

/// Where the program is: a child of this engine, or a program a keeper holds (PROTOCOL-2.md, "Agents that outlive a
/// restart"), started now or by an engine before this one.
enum Io {
    Own(Own),
    Kept(crate::keep::Kept),
}

struct Own {
    child: Child,
    /// Ends what the child started (on Windows its Job Object); dropped with it.
    tree: proc::Tree,
    input: mpsc::UnboundedSender<Msg>,
    out: BufReader<ChildStdout>,
    stderr: Arc<Mutex<VecDeque<u8>>>,
    stderr_task: Option<tokio::task::JoinHandle<()>>,
    buf: Vec<u8>,
    /// The program has ended (its output may still be read).
    exited: bool,
}

/// What goes to the program: a line (with how many lines of its output had been read when it was sent, for a kept
/// program's journal), the end of its input; and for a kept program, a stop and the engine being done with it.
pub(crate) enum Msg {
    Line(u64, String),
    Close,
    Stop(u64),
    Quit,
}

/// A handle that writes lines to the agent from anywhere.
#[derive(Clone)]
pub struct Input {
    tx: mpsc::UnboundedSender<Msg>,
    /// A kept program picked up again: what it was already sent, which is not sent twice.
    pub(crate) dedup: Option<Arc<crate::keep::Dedup>>,
}

impl Input {
    pub fn send(&self, line: String) {
        let seen = match &self.dedup {
            Some(d) => match d.sent_before(&line) {
                Some(seen) => seen,
                None => return,
            },
            None => 0,
        };
        let _ = self.tx.send(Msg::Line(seen, line));
    }
    pub fn close(&self) {
        let _ = self.tx.send(Msg::Close);
    }
    /// A kept program's input (keep.rs).
    pub(crate) fn kept(tx: mpsc::UnboundedSender<Msg>, dedup: Arc<crate::keep::Dedup>) -> Input {
        Input { tx, dedup: Some(dedup) }
    }
}

impl AgentChild {
    pub async fn start(
        program: &Path,
        args: &[String],
        cwd: &Path,
        env: &[(String, Option<String>)],
    ) -> std::io::Result<AgentChild> {
        let (exe, mut all) = proc::launch(program);
        all.extend(args.iter().cloned());
        #[cfg(windows)]
        let (child, tree, mut stdin, stdout, stderr_pipe) = {
            let (stdin, input) = agent_pipe(true).await?;
            let (stdout, output) = agent_pipe(false).await?;
            let (stderr, error) = agent_pipe(false).await?;
            let (child, tree) = proc::spawn_with_stdio(&exe, &all, cwd, env, [input, output, error])?;
            (child, tree, stdin, stdout, stderr)
        };
        #[cfg(not(windows))]
        let (child, tree, mut stdin, stdout, stderr_pipe) = {
            let (mut child, tree) = proc::spawn(&exe, &all, cwd, env)?;
            let stdin = child.stdin.take().expect("piped stdin");
            let stdout = child.stdout.take().expect("piped stdout");
            let stderr = child.stderr.take().expect("piped stderr");
            (child, tree, stdin, stdout, stderr)
        };
        // PREVIEW.md: what this agent's process group serves may be shown in its thread's Preview pane.
        crate::preview::agent_started(child.id(), cwd);
        let (tx, mut rx) = mpsc::unbounded_channel::<Msg>();
        tokio::spawn(async move {
            while let Some(m) = rx.recv().await {
                let mut line = match m {
                    Msg::Line(_, l) => l,
                    Msg::Close => break,
                    Msg::Stop(_) | Msg::Quit => continue,
                };
                line.push('\n');
                if stdin.write_all(line.as_bytes()).await.is_err() || stdin.flush().await.is_err() {
                    break;
                }
            }
            let _ = stdin.shutdown().await;
        });
        let stderr = Arc::new(Mutex::new(VecDeque::new()));
        let stderr_task = Some(tokio::spawn(keep_tail(stderr_pipe, stderr.clone())));
        Ok(AgentChild {
            io: Io::Own(Own {
                child,
                tree,
                input: tx,
                out: BufReader::with_capacity(64 * 1024, stdout),
                stderr,
                stderr_task,
                buf: Vec::new(),
                exited: false,
            }),
        })
    }

    /// A run's program: under a keeper where this run is kept (picked up as it is when an engine before this one
    /// started it), otherwise a child of this engine.
    pub async fn start_for(
        ctx: &super::RunCtx,
        program: &Path,
        args: &[String],
        cwd: &Path,
        env: &[(String, Option<String>)],
    ) -> std::io::Result<AgentChild> {
        // Reusing a warm ACP process bypasses start_for. Every fresh launch,
        // including a fallback to a different transport, must wait for its exit.
        if let Some(w) = &ctx.warm {
            w.pool.end_and_wait(&ctx.thread_id).await;
        }
        // r11-more: another instance of an agent starts with its own config folder, whatever its driver gave.
        let mut env = env.to_vec();
        env.extend(ctx.search.instance_env());
        let env = env.as_slice();
        if let Some(k) = &ctx.keep {
            let (exe, mut all) = proc::launch(program);
            all.extend(args.iter().cloned());
            let kept = k.start(&exe, &all, cwd, env).await?;
            crate::preview::agent_started(kept.pid(), cwd);
            return Ok(AgentChild { io: Io::Kept(kept) });
        }
        Self::start(program, args, cwd, env).await
    }

    pub fn input(&self) -> Input {
        match &self.io {
            Io::Own(o) => Input { tx: o.input.clone(), dedup: None },
            Io::Kept(k) => k.input(),
        }
    }

    pub fn send(&self, line: String) {
        self.input().send(line);
    }

    pub fn close_input(&self) {
        self.input().close();
    }

    /// The next line of standard output, without its line end; `None` at the end.
    pub async fn next_line(&mut self) -> Option<String> {
        match &mut self.io {
            Io::Own(o) => o.next_line().await,
            Io::Kept(k) => k.next_line().await,
        }
    }

    /// The last lines of standard error.
    pub fn stderr_lines(&self, n: usize) -> Vec<String> {
        let bytes: Vec<u8> = match &self.io {
            Io::Own(o) => o.stderr.lock().unwrap().iter().copied().collect(),
            Io::Kept(k) => k.stderr(STDERR_KEEP),
        };
        let text = String::from_utf8_lossy(&bytes);
        let lines: Vec<String> = text.lines().map(|l| l.trim_end().to_string()).filter(|l| !l.is_empty()).collect();
        lines[lines.len().saturating_sub(n)..].to_vec()
    }

    /// Waits for the program to end by itself, for at most `limit`, and for what it wrote to
    /// standard error to be read (for at most a second more: a child it left may hold the pipe).
    pub async fn wait(&mut self, limit: Duration) -> Option<i32> {
        let o = match &mut self.io {
            Io::Own(o) => o,
            Io::Kept(k) => return k.wait(limit).await,
        };
        let code = match tokio::time::timeout(limit, o.child.wait()).await {
            Ok(Ok(st)) => Some(st.code().unwrap_or(-1)),
            _ => None,
        };
        if code.is_some()
            && let Some(task) = o.stderr_task.take()
        {
            let _ = tokio::time::timeout(Duration::from_secs(1), task).await;
        }
        code
    }

    /// EOF can precede process exit. Don't let a timed-out writer outlive its turn.
    pub async fn finish(&mut self) -> Option<i32> {
        // A keeper reports actual process exit. Its stream can also end because
        // the engine is restarting, when the provider must continue running.
        if let Io::Kept(k) = &mut self.io {
            return k.wait(Duration::from_secs(5)).await;
        }
        self.close_input();
        let code = self.wait(Duration::from_secs(5)).await;
        if code.is_none() {
            self.stop_gently(Duration::ZERO).await;
        }
        code
    }

    /// Allow session writes to finish in the background. A following turn shortens
    /// the idle grace period, but still waits for this process to exit.
    pub fn retire(mut self, sink: &crate::run::RunSink) {
        sink.retire(move |mut cancel| async move {
            self.close_input();
            tokio::select! {
                _ = cancel.changed() => self.stop_gently(Duration::from_secs(2)).await,
                _ = self.stop_gently(super::line_turn::LEAVE) => {}
            }
        });
    }

    /// Stops it: an interrupt, then after `grace` the whole tree.
    pub async fn stop(&mut self, grace: Duration) {
        let o = match &mut self.io {
            Io::Own(o) => o,
            Io::Kept(k) => return k.stop(grace).await,
        };
        proc::interrupt(&o.child);
        let _ = o.input.send(Msg::Close);
        if tokio::time::timeout(grace, o.child.wait()).await.is_err() {
            proc::kill_tree(&mut o.child, &o.tree, Duration::from_secs(2)).await;
        } else {
            // The agent ended; what it started in its group ends too.
            proc::kill_tree(&mut o.child, &o.tree, Duration::from_millis(100)).await;
        }
    }

    /// Stops it without a signal first: its input is closed (after anything already sent) and
    /// it has `grace` to end before the whole tree is ended.
    pub async fn stop_gently(&mut self, grace: Duration) {
        self.close_input();
        let o = match &mut self.io {
            Io::Own(o) => o,
            Io::Kept(k) => {
                if k.wait(grace).await.is_none() {
                    k.stop(Duration::from_secs(2)).await;
                }
                return;
            }
        };
        if tokio::time::timeout(grace, o.child.wait()).await.is_err() {
            proc::kill_tree(&mut o.child, &o.tree, Duration::from_secs(2)).await;
        }
    }

    pub fn id(&self) -> Option<u32> {
        match &self.io {
            Io::Own(o) => o.child.id(),
            Io::Kept(k) => k.pid(),
        }
    }
}

impl Own {
    async fn next_line(&mut self) -> Option<String> {
        loop {
            self.buf.clear();
            let mut too_long = false;
            loop {
                // The output ends when the pipe does, or soon after the program itself has ended: a process it left
                // behind can hold the pipe open (on Windows it inherits the program's handles), and must not keep
                // the run going. What the program wrote before it ended is still read.
                let read = if self.exited {
                    tokio::time::timeout(AFTER_EXIT, self.out.fill_buf()).await.unwrap_or(Ok(&[]))
                } else {
                    tokio::select! {
                        r = self.out.fill_buf() => r,
                        _ = self.child.wait() => {
                            self.exited = true;
                            continue;
                        }
                    }
                };
                let chunk = match read {
                    Ok([]) => {
                        if self.buf.is_empty() && !too_long {
                            return None;
                        }
                        break;
                    }
                    Ok(c) => c,
                    Err(_) => return None,
                };
                match chunk.iter().position(|b| *b == b'\n') {
                    Some(i) => {
                        if !too_long {
                            self.buf.extend_from_slice(&chunk[..i]);
                        }
                        self.out.consume(i + 1);
                        break;
                    }
                    None => {
                        let n = chunk.len();
                        if self.buf.len() + n > LINE_MAX {
                            too_long = true;
                            self.buf.clear();
                        } else if !too_long {
                            self.buf.extend_from_slice(chunk);
                        }
                        self.out.consume(n);
                    }
                }
            }
            if too_long {
                continue;
            }
            if self.buf.ends_with(b"\r") {
                self.buf.pop();
            }
            return Some(String::from_utf8_lossy(&self.buf).into_owned());
        }
    }
}

impl Drop for AgentChild {
    /// An agent that ended by itself leaves what it started running (a dev server), on a PC as on a Mac: its Job
    /// Object is released before it closes. One still running here is ended with its tree, as before. A kept one is
    /// let go by its keeper, unless this engine is ending for a restart: then it goes on.
    fn drop(&mut self) {
        match &mut self.io {
            Io::Own(o) => {
                if matches!(o.child.try_wait(), Ok(Some(_))) {
                    o.tree.release();
                }
            }
            Io::Kept(k) => k.done(),
        }
    }
}

/// The longest line read; a longer one is skipped (a tool result can be large, not unbounded).
#[cfg_attr(not(unix), allow(dead_code))]
pub(crate) const LINE_CAP: usize = LINE_MAX;

async fn keep_tail(pipe: impl AsyncRead + Unpin, keep: Arc<Mutex<VecDeque<u8>>>) {
    let mut rd = BufReader::new(pipe);
    loop {
        let chunk = match rd.fill_buf().await {
            Ok([]) => break,
            Ok(c) => c.to_vec(),
            Err(_) => break,
        };
        rd.consume(chunk.len());
        let mut k = keep.lock().unwrap();
        k.extend(chunk);
        let over = k.len().saturating_sub(STDERR_KEEP);
        k.drain(..over);
    }
}
