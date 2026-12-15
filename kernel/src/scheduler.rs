// File: kernel/src/scheduler.rs

use log::info;
use alloc::string::String;
use core::sync::atomic::{
    AtomicBool,
    AtomicU64,
    Ordering,
};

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



/// Return the first READY process found in the process table.
pub fn next_ready_pid() -> Option<Pid> {
    let table = PROCESS_TABLE.lock();

    let len = table.len();

    if len == 0 {
        return None;
    }

    let last =
        LAST_SELECTED_PID.load(Ordering::SeqCst);

    let start_index = table
        .iter()
        .position(|p| p.pid == last)
        .map(|i| (i + 1) % len)
        .unwrap_or(0);

    for offset in 0..len {
        let index = (start_index + offset) % len;

        let proc = &table[index];

        if proc.state == ProcessState::Ready {
            LAST_SELECTED_PID.store(
                proc.pid,
                Ordering::SeqCst,
            );

            return Some(proc.pid);
        }
    }

    None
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
    let current = current_pid();
    let next = select_next_process()?;


    if current == next {
            return Some(next);
        }


    if current != 0 && current != next {
        set_process_state(current, ProcessState::Ready);
    }

    mark_running(next);
    set_current_pid(next);

    validate_scheduler();

    info!(
        "[SCHED] pid={} -> pid={}",
        current,
        next
    );

    Some(next)
}

/// Future scheduler entry point from timer ticks.
pub fn scheduler_tick() {
    let ticks = crate::time::get_ticks();

    if ticks % SCHED_INTERVAL == 0 {
        log::info!(
            "[SCHED] scheduling opportunity tick={}",
            ticks
        );

       // request_schedule();
    }
}


/// Dump scheduler state to the serial log.
pub fn dump_scheduler_state() {
    let current = current_pid();

    info!("=== SCHEDULER ===");
    info!("current_pid={}", current);

    
    let ready = runnable_count();

    let running = running_count();

    let waiting = waiting_count();

    let exited = exited_count();


    info!(
        "ready={} running={} waiting={} exited={}",
        ready,
        running,
        waiting,
        exited,
    );

    let table = PROCESS_TABLE.lock();

    for proc in table.iter() {
        info!(
            "pid={} state={:?} name={}",
            proc.pid,
            proc.state,
            proc.name
        );
    }

    info!("=================");
}

pub fn runnable_count() -> usize {
    let table = PROCESS_TABLE.lock();

    table
        .iter()
        .filter(|p| p.state == ProcessState::Ready)
        .count()
}

pub fn running_count() -> usize {
    let table = PROCESS_TABLE.lock();

    table
        .iter()
        .filter(|p| p.state == ProcessState::Running)
        .count()
}

pub fn exited_count() -> usize {
    let table = PROCESS_TABLE.lock();

    table
        .iter()
        .filter(|p| p.state == ProcessState::Exited)
        .count()
}

pub fn waiting_count() -> usize {
    let table = PROCESS_TABLE.lock();

    table
        .iter()
        .filter(|p| p.state == ProcessState::Waiting)
        .count()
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

    SCHED_PENDING.store(
        true,
        Ordering::SeqCst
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

    let table = PROCESS_TABLE.lock();

    table.iter().any(|p|
        p.pid == current &&
        p.state == ProcessState::Running
    )
}

pub fn select_next_process() -> Option<Pid> {
    next_ready_pid()
}

pub fn total_processes() -> usize {
    let table = PROCESS_TABLE.lock();
    table.len()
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
    let table = PROCESS_TABLE.lock();

    table.iter().any(|p| p.pid == pid)
}

pub fn process_state(
    pid: Pid,
) -> Option<ProcessState> {
    let table = PROCESS_TABLE.lock();

    table
        .iter()
        .find(|p| p.pid == pid)
        .map(|p| p.state)
}

pub fn process_name(
    pid: Pid,
) -> Option<String> {
    let table = PROCESS_TABLE.lock();

    table
        .iter()
        .find(|p| p.pid == pid)
        .map(|p| p.name.clone())
}

pub fn scheduler_audit() {
    info!("=== SCHEDULER AUDIT ===");

    validate_scheduler();

    scheduler_stats();

    info!("=======================");
}