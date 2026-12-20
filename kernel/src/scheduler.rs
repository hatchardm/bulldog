// File: kernel/src/scheduler.rs

use log::info;
use alloc::string::String;
use core::sync::atomic::{
    AtomicBool,
    AtomicU64,
    Ordering,
};

use alloc::vec::Vec;
use crate::process::{
    current_pid,
    set_current_pid,
    mark_running,
    set_process_state,
    ProcessState,
    Pid,
    PROCESS_TABLE,
};

const SCHED_INTERVAL: u64 = 1000;
static LAST_SELECTED_PID: AtomicU64 = AtomicU64::new(0);
static SCHED_PENDING: AtomicBool = AtomicBool::new(false);
static SCHED_REQUESTS: AtomicU64 = AtomicU64::new(0);
static SCHED_PROCESSED: AtomicU64 = AtomicU64::new(0);


/// Return the first READY process found in the process table.
pub fn next_ready_pid() -> Option<Pid> {
    crate::process::with_process_table(|table| {
        let last = LAST_SELECTED_PID.load(Ordering::SeqCst);

        let index = find_next_ready_index(table, last)?;

        Some(table[index].pid)
    })
}

/// Simple cooperative scheduler.
///
/// Current implementation:
/// - Finds a READY process
/// - Moves current RUNNING process back to READY
/// - Marks next process RUNNING
/// - Updates CURRENT_PID
///
/// No context switching is performed yet.
pub fn schedule() -> Option<Pid> {
    let transition =
        crate::process::with_process_table(|table| {

            let current = current_pid();

            let last =
                LAST_SELECTED_PID.load(Ordering::SeqCst);

            // Confirm the recorded current process
            // is actually Running.
            if current != 0 {
                let valid_current = table.iter().any(|p| {
                    p.pid == current
                        && p.state == ProcessState::Running
                });

                if !valid_current {
                    return None;
                }
            } else if table.iter().any(|p| {
                p.state == ProcessState::Running
            }) {
                return None;
            }

            // Find the next Ready process.
            let next_index =
                find_next_ready_index(table, last)?;

            let next = table[next_index].pid;

            // Move the previous Running process
            // back to Ready.
            if current != 0 {
                if let Some(proc) = table
                    .iter_mut()
                    .find(|p| p.pid == current)
                {
                    proc.state = ProcessState::Ready;
                }
            }

            // Mark the selected process Running.
            table[next_index].state =
                ProcessState::Running;

            // Commit scheduler ownership.
            set_current_pid(next);

            // Advance round-robin cursor only
            // after successful selection.
            LAST_SELECTED_PID.store(
                next,
                Ordering::SeqCst,
            );

            Some((current, next))
        });

    // The process-table lock has been released.

    if let Some((current, next)) = transition {
        info!(
            "[SCHED] pid={} -> pid={}",
            current,
            next
        );

        validate_scheduler();

        Some(next)
    } else {
        None
    }
}

/// Future scheduler entry point from timer ticks.
pub fn scheduler_tick() {
    let ticks = crate::time::get_ticks();

    if ticks % SCHED_INTERVAL == 0 {
        request_schedule();
    }
}


/// Dump scheduler state to the serial log.
pub fn dump_scheduler_state() {
    let current = current_pid();

    let (ready, running, waiting, exited, snapshot) =
        crate::process::with_process_table(|table| {
            let mut ready = 0;
            let mut running = 0;
            let mut waiting = 0;
            let mut exited = 0;

            let mut snapshot =
                Vec::with_capacity(table.len());

            for proc in table.iter() {
                match proc.state {
                    ProcessState::Ready => ready += 1,
                    ProcessState::Running => running += 1,
                    ProcessState::Waiting => waiting += 1,
                    ProcessState::Exited => exited += 1,
                }

                snapshot.push((
                    proc.pid,
                    proc.state,
                    proc.name.clone(),
                ));
            }

            (
                ready,
                running,
                waiting,
                exited,
                snapshot,
            )
        });

    info!("=== SCHEDULER ===");
    info!("current_pid={}", current);

    info!(
        "ready={} running={} waiting={} exited={}",
        ready,
        running,
        waiting,
        exited,
    );

    for (pid, state, name) in snapshot.iter() {
        info!(
            "pid={} state={:?} name={}",
            pid,
            state,
            name,
        );
    }

    info!("=================");
}

pub fn runnable_count() -> usize {
    crate::process::with_process_table(|table| {
        table
            .iter()
            .filter(|p| p.state == ProcessState::Ready)
            .count()
    })
}

pub fn running_count() -> usize {
    crate::process::with_process_table(|table| {
        table
            .iter()
            .filter(|p| p.state == ProcessState::Running)
            .count()
    })
}

pub fn exited_count() -> usize {
    crate::process::with_process_table(|table| {
        table
            .iter()
            .filter(|p| p.state == ProcessState::Exited)
            .count()
    })
}

pub fn waiting_count() -> usize {
    crate::process::with_process_table(|table| {
        table
            .iter()
            .filter(|p| p.state == ProcessState::Waiting)
            .count()
    })
}

pub fn sleep_process(pid: Pid) {
    set_process_state(pid, ProcessState::Waiting);

    validate_scheduler();

    info!(
        "[SCHED] pid={} -> Waiting",
        pid
    );
}

pub fn wake_process(pid: Pid) {
    set_process_state(pid, ProcessState::Ready);

    validate_scheduler();

    info!(
        "[SCHED] pid={} -> Ready",
        pid
    );
}

pub fn yield_now() {
    info!(
        "[SCHED] yield requested by pid={}",
        current_pid()
    );

    schedule();
}

pub fn request_schedule() {
    SCHED_REQUESTS.fetch_add(
        1,
        Ordering::Relaxed,
    );

    SCHED_PENDING.store(
        true,
        Ordering::SeqCst,
    );
}

pub fn scheduling_pending() -> bool {
    SCHED_PENDING.swap(
        false,
        Ordering::SeqCst
    )
}

pub fn process_pending_schedule() {
    if scheduling_pending() {
        SCHED_PROCESSED.fetch_add(
            1,
            Ordering::Relaxed,
        );

        info!(
            "[SCHED] processing deferred schedule current={} ready={} running={} waiting={} exited={}",
            current_pid(),
            runnable_count(),
            running_count(),
            waiting_count(),
            exited_count(),
        );

        schedule();
    }
}

pub fn validate_scheduler() {
    let running = running_count();

    if running > 1 {
        info!(
            "[SCHED] ERROR: {} processes marked Running",
            running
        );
    }

    if running == 0 {
        info!(
            "[SCHED] WARNING: no Running process"
        );
    }

    let current = current_pid();

    if current == 0 {
        info!(
            "[SCHED] WARNING: CURRENT_PID is 0"
        );
        return;
    }

    match process_state(current) {
        Some(ProcessState::Running) => {}

        Some(state) => {
            info!(
                "[SCHED] WARNING: CURRENT_PID={} state={:?}",
                current,
                state
            );
        }

        None => {
            info!(
                "[SCHED] WARNING: CURRENT_PID={} not found",
                current
            );
        }
    }
}

pub fn has_runnable_processes() -> bool {
    runnable_count() > 0
}

pub fn is_runnable(pid: Pid) -> bool {
    let table = PROCESS_TABLE.lock();

    table.iter().any(|p|
        p.pid == pid &&
        p.state == ProcessState::Ready
    )
}

pub fn current_process_is_running() -> bool {
    let current = current_pid();

    crate::process::with_process_table(|table| {
        table.iter().any(|p| {
            p.pid == current &&
            p.state == ProcessState::Running
        })
    })
}

pub fn select_next_process() -> Option<Pid> {
    next_ready_pid()
}

pub fn total_processes() -> usize {
    crate::process::with_process_table(|table| {
        table.len()
    })
}

pub fn current_process_name() -> Option<String> {
    process_name(current_pid())
}

pub fn scheduler_stats() {
    info!("=== SCHEDULER STATS ===");

    info!(
        "total={} ready={} running={} waiting={} exited={}",
        total_processes(),
        runnable_count(),
        running_count(),
        waiting_count(),
        exited_count(),
    );

    if let Some(name) = current_process_name() {
        info!(
            "current_pid={} current_name={}",
            current_pid(),
            name
        );
    }

    info!("=======================");
}

pub fn scheduler_summary() {
    if let Some(name) = current_process_name() {
        info!(
            "[SCHED] current={} ({})",
            current_pid(),
            name
        );
    }
}

pub fn process_exists(pid: Pid) -> bool {
    crate::process::with_process_table(|table| {
        table.iter().any(|p| p.pid == pid)
    })
}

pub fn process_state(
    pid: Pid,
) -> Option<ProcessState> {
    crate::process::with_process_table(|table| {
        table
            .iter()
            .find(|p| p.pid == pid)
            .map(|p| p.state)
    })
}


pub fn process_name(
    pid: Pid,
) -> Option<String> {
    crate::process::with_process_table(|table| {
        table
            .iter()
            .find(|p| p.pid == pid)
            .map(|p| p.name.clone())
    })
}

pub fn scheduler_audit() {
    info!("=== SCHEDULER AUDIT ===");

    validate_scheduler();

    scheduler_stats();

    info!("=======================");
}

fn find_next_ready_index(
    table: &[crate::process::Process],
    last: Pid,
) -> Option<usize> {
    let len = table.len();

    if len == 0 {
        return None;
    }

    let start = table
        .iter()
        .position(|p| p.pid == last)
        .map(|i| (i + 1) % len)
        .unwrap_or(0);

    for offset in 0..len {
        let index = (start + offset) % len;

        if table[index].state == ProcessState::Ready {
            return Some(index);
        }
    }

    None
}

pub fn is_schedule_pending() -> bool {
    SCHED_PENDING.load(Ordering::SeqCst)
}

pub fn schedule_request_count() -> u64 {
    SCHED_REQUESTS.load(Ordering::Relaxed)
}

pub fn schedule_processed_count() -> u64 {
    SCHED_PROCESSED.load(Ordering::Relaxed)
}

pub fn scheduler_request_stats() {
    info!("=== SCHEDULER REQUEST STATS ===");

    info!(
        "requests={} processed={} pending={}",
        schedule_request_count(),
        schedule_processed_count(),
        is_schedule_pending(),
    );

    info!("===============================");
}