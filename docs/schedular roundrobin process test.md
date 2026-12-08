Replace this section in lib.rs under 
 info!("=== TEST: Initial State ===");
   scheduler::dump_scheduler_state();

   
info!("=== TEST: Sleep PID 2 ===");
scheduler::sleep_process(p2);
scheduler::dump_scheduler_state();
 
info!("=== TEST: Wake PID 2 ===");
scheduler::wake_process(p2);
scheduler::dump_scheduler_state();
 
info!("=== TEST: Yield ===");
scheduler::yield_now();
 
x86_64::instructions::interrupts::disable();
scheduler::dump_scheduler_state();
x86_64::instructions::interrupts::enable();
 
info!("=== TEST: Deferred Schedule ===");
 
x86_64::instructions::interrupts::disable();
 
scheduler::request_schedule();
scheduler::process_pending_schedule();
scheduler::dump_scheduler_state();
 
x86_64::instructions::interrupts::enable();
With this
info!("=== TEST: Yield #1 ===");
scheduler::yield_now();
scheduler::dump_scheduler_state();
 
info!("=== TEST: Yield #2 ===");
scheduler::yield_now();
scheduler::dump_scheduler_state();
 
info!("=== TEST: Yield #3 ===");
scheduler::yield_now();
scheduler::dump_scheduler_state();
 
info!("=== TEST: Yield #4 ===");
scheduler::yield_now();
scheduler::dump_scheduler_state();
But there's one more important change

At the top of the test block change:

Current:

let p1 = process::create_process("sched_test_1");
let p2 = process::create_process("sched_test_2");
let p3 = process::create_process("sched_waiting");
 
process::mark_waiting(p3);

To:

let p1 = process::create_process("sched_test_1");
let p2 = process::create_process("sched_test_2");
let p3 = process::create_process("sched_test_3");

and remove:

process::mark_waiting(p3);

