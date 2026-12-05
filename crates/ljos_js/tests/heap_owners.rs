//! What the heap holds, charged to who made it ([`JsHost::add_heap_owner`]):
//! a count per owner that QuickJS keeps as it allocates and frees, and a
//! quota that refuses room in that owner's runs only.

use std::time::{Duration, Instant};

use ljos_js::{HeapOwner, JsConfig, JsFault, JsHost};

const MIB: usize = 1024 * 1024;
/// What a job may free or round besides what it is measured for.
const SLACK: usize = 64 * 1024;

fn host(limit_mib: usize) -> JsHost {
    JsHost::new(JsConfig {
        memory_limit: Some(limit_mib * MIB),
        ..JsConfig::default()
    })
    .unwrap()
}

/// Runs `src` with what it makes charged to `owner`.
fn run_as(host: &JsHost, owner: HeapOwner, src: &str) -> Result<(), JsFault> {
    let before = host.set_heap_owner(owner);
    let out = host.enter("run", host.config().slice, |s| s.eval::<(), _>(src));
    host.set_heap_owner(before);
    out
}

#[test]
fn what_an_owner_makes_is_charged_to_it_and_credited_back_when_freed() {
    let host = host(64);
    let plugin = host.add_heap_owner("plugin", None).unwrap();
    let before = host.heap_held_by(plugin);
    run_as(&host, plugin, "globalThis.b = new ArrayBuffer(1048576)").unwrap();
    let held = host.heap_held_by(plugin);
    assert!(held >= before + MIB, "{before} -> {held}");
    // The host frees it: still the plugin's to be credited.
    let host_held = host.heap_held_by(HeapOwner::HOST);
    run_as(&host, HeapOwner::HOST, "globalThis.b = null").unwrap();
    assert!(host.collect_now());
    let after = host.heap_held_by(plugin);
    assert!(after + MIB <= held, "{held} -> {after}");
    // What the plugin's run left besides, the global's property, is small.
    assert!(after < before + 64 * 1024, "{before} -> {after}");
    // And none of the buffer was ever the host's.
    assert!(host.heap_held_by(HeapOwner::HOST) < host_held + 64 * 1024);
}

#[test]
fn an_owner_past_its_quota_runs_out_and_the_rest_keep_the_room() {
    let host = host(64);
    let plugin = host.add_heap_owner("plugin", Some(4 * MIB)).unwrap();
    let err = run_as(
        &host,
        plugin,
        "globalThis.kept = []; for (let i = 0; i < 16; i++) kept.push(new ArrayBuffer(1048576))",
    )
    .unwrap_err();
    let JsFault::JsOutOfMemory { what, .. } = &err else {
        panic!("{err:?}");
    };
    assert!(what.contains("plugin is at its quota of 4.0 MiB"), "{what}");
    // What it kept stays its own, under the quota.
    let held = host.heap_held_by(plugin);
    assert!((3 * MIB..=4 * MIB).contains(&held), "{held}");
    // Far more than the plugin's quota is the host's to take.
    run_as(
        &host,
        HeapOwner::HOST,
        "globalThis.big = new ArrayBuffer(16777216)",
    )
    .unwrap();
    // And the plugin keeps running in what it has.
    run_as(&host, plugin, "globalThis.n = kept.length + 1").unwrap();
}

#[test]
fn growing_a_block_another_owner_made_is_charged_whole_to_the_one_growing_it() {
    let host = host(64);
    let plugin = host.add_heap_owner("plugin", None).unwrap();
    run_as(&host, HeapOwner::HOST, "globalThis.list = [1, 2, 3]").unwrap();
    let before = host.heap_held_by(plugin);
    run_as(
        &host,
        plugin,
        "for (let i = 0; i < 200000; i++) list.push(i)",
    )
    .unwrap();
    // 200k values of 16 bytes, in the array the host made.
    assert!(host.heap_held_by(plugin) >= before + 3 * MIB, "{before}");
    run_as(&host, HeapOwner::HOST, "globalThis.list = null").unwrap();
    assert!(host.heap_held_by(plugin) < before + 64 * 1024);
}

#[test]
fn a_promise_job_is_charged_to_the_owner_that_queued_it() {
    let host = host(64);
    let plugin = host.add_heap_owner("plugin", None).unwrap();
    run_as(
        &host,
        plugin,
        "(async () => { await null; globalThis.late = new ArrayBuffer(1048576) })()",
    )
    .unwrap();
    let before = host.heap_held_by(plugin);
    let host_before = host.heap_held_by(HeapOwner::HOST);
    let pumped = host.pump_jobs(Instant::now() + Duration::from_secs(1));
    assert!(pumped.faults.is_empty(), "{:?}", pumped.faults);
    let (held, host_held) = (
        host.heap_held_by(plugin),
        host.heap_held_by(HeapOwner::HOST),
    );
    let told = format!(
        "ran {}, plugin {before} -> {held}, host {host_before} -> {host_held}",
        pumped.ran
    );
    // The job also lets go of the async function's own state, which the
    // plugin made, and the system allocator rounds a large block up only
    // when it maps it: a few KiB either way, never the buffer.
    assert!(held + SLACK >= before + MIB, "{told}");
    assert!(host_held < host_before + MIB, "{told}");
}

#[test]
fn a_promise_job_past_its_owners_quota_is_refused_room() {
    let host = host(64);
    let plugin = host.add_heap_owner("plugin", Some(2 * MIB)).unwrap();
    // Running out is catchable, so an async function's turns reject its
    // promise rather than fail the job: the refusal is what to see.
    run_as(
        &host,
        plugin,
        "(async () => { await null; globalThis.late = new ArrayBuffer(4194304) })()\
           .catch(e => { globalThis.why = String(e) })",
    )
    .unwrap();
    let pumped = host.pump_jobs(Instant::now() + Duration::from_secs(1));
    assert!(pumped.faults.is_empty(), "{:?}", pumped.faults);
    let why = host
        .enter("why", host.config().slice, |s| {
            s.eval::<String, _>("String(globalThis.why)")
        })
        .unwrap();
    assert!(why.contains("out of memory"), "{why}");
    assert!(host.heap_held_by(plugin) < 2 * MIB);
    // The host, queuing the same, has the room.
    run_as(
        &host,
        HeapOwner::HOST,
        "(async () => { await null; globalThis.late = new ArrayBuffer(4194304) })()",
    )
    .unwrap();
    let pumped = host.pump_jobs(Instant::now() + Duration::from_secs(1));
    assert!(pumped.faults.is_empty(), "{:?}", pumped.faults);
    let size = host
        .enter("size", host.config().slice, |s| {
            s.eval::<u32, _>("globalThis.late.byteLength")
        })
        .unwrap();
    assert_eq!(size, 4194304);
}

#[test]
fn the_default_quota_is_a_part_of_the_limit_and_follows_it() {
    let host = host(64);
    let plugin = host.add_heap_owner("plugin", None).unwrap();
    let given = host.add_heap_owner("given", Some(3 * MIB)).unwrap();
    assert_eq!(host.heap_quota_of(plugin), Some(16 * MIB));
    assert_eq!(host.heap_quota_of(given), Some(3 * MIB));
    assert_eq!(host.heap_quota_of(HeapOwner::HOST), None);
    assert!(host.set_memory_limit(Some(128 * MIB)));
    assert_eq!(host.heap_quota_of(plugin), Some(32 * MIB));
    assert_eq!(host.heap_quota_of(given), Some(3 * MIB));
    // The quota in force is the new one: 20 MiB fits 32, not 16.
    run_as(&host, plugin, "globalThis.k = new ArrayBuffer(20971520)").unwrap();
    assert!(host.set_memory_limit(None));
    assert_eq!(host.heap_quota_of(plugin), None);
}

#[test]
fn the_owners_nearest_their_quota_come_first() {
    let host = host(64);
    let far = host.add_heap_owner("far", Some(32 * MIB)).unwrap();
    let near = host.add_heap_owner("near", Some(2 * MIB)).unwrap();
    run_as(&host, far, "globalThis.a = new ArrayBuffer(1048576)").unwrap();
    run_as(&host, near, "globalThis.b = new ArrayBuffer(1048576)").unwrap();
    let owners = host.heap_pressure().owners;
    let names: Vec<_> = owners.iter().map(|o| o.name.as_str()).collect();
    assert_eq!(names, ["near", "far"]);
    assert_eq!(owners[0].owner, near);
    assert!(owners[0].held >= MIB);
}

#[test]
fn a_host_has_at_most_255_owners() {
    let host = host(64);
    for i in 0..255 {
        assert!(host.add_heap_owner(&format!("p{i}"), None).is_some());
    }
    assert!(host.add_heap_owner("one more", None).is_none());
}

/// Keeps `mib` buffers of 1 MiB in `globalThis.kept`, made by `owner`.
fn keep(host: &JsHost, owner: HeapOwner, mib: usize) {
    run_as(
        host,
        owner,
        &format!(
            "globalThis.kept ??= []; while (kept.length < {mib}) kept.push(new ArrayBuffer(1048576))"
        ),
    )
    .unwrap();
}

fn warned(host: &JsHost, owner: HeapOwner) -> bool {
    let owners = host.heap_owners();
    owners.iter().find(|o| o.owner == owner).unwrap().warned
}

#[test]
fn an_owner_past_three_quarters_of_its_quota_is_warned_of_until_below_five_eighths() {
    let host = host(64);
    let plugin = host.add_heap_owner("plugin", Some(16 * MIB)).unwrap();
    keep(&host, plugin, 11);
    host.collect_now();
    assert!(!warned(&host, plugin), "{:?}", host.heap_owners());
    // Past 12 MiB of 16 after collecting.
    keep(&host, plugin, 14);
    host.collect_now();
    assert!(warned(&host, plugin), "{:?}", host.heap_owners());
    // Between five eighths and three quarters: still warned of, not again.
    run_as(&host, HeapOwner::HOST, "kept.length = 11").unwrap();
    host.collect_now();
    assert!(warned(&host, plugin), "{:?}", host.heap_owners());
    // Below 10 MiB: the next time past three quarters is warned of again.
    run_as(&host, HeapOwner::HOST, "kept.length = 8").unwrap();
    host.collect_now();
    assert!(!warned(&host, plugin), "{:?}", host.heap_owners());
    keep(&host, plugin, 14);
    host.collect_now();
    assert!(warned(&host, plugin), "{:?}", host.heap_owners());
}
