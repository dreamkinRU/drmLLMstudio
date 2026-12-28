use drm_resources::{Budget, Request, ResourceGovernor};
use std::collections::BTreeMap;
use std::sync::{Arc, Barrier};
use std::thread;

#[test]
fn concurrent_reserve_never_exceeds_budget() {
    let limits = Budget {
        ram_bytes: 1000,
        vram_bytes: BTreeMap::from([("gpu0".to_string(), 500u64)]),
    };
    let governor = Arc::new(ResourceGovernor::new(limits).unwrap());
    let barrier = Arc::new(Barrier::new(33)); // 32 workers + main
    let mut handles = Vec::new();
    for _ in 0..32 {
        let governor = governor.clone();
        let barrier = barrier.clone();
        handles.push(thread::spawn(move || {
            // Everyone holds one 100 RAM / 50 VRAM reservation at the same time.
            let reservation = governor
                .reserve(Request {
                    ram_bytes: 100,
                    gpu: Some(("gpu0".to_string(), 50)),
                })
                .ok();
            barrier.wait();
            let snapshot = governor.snapshot().unwrap();
            barrier.wait();
            drop(reservation);
            snapshot
        }));
    }
    barrier.wait();
    let live = governor.snapshot().unwrap();
    barrier.wait();
    // At the barrier instant at most 10 x (100 RAM, 50 VRAM) can be alive.
    assert!(
        live.reserved.ram_bytes <= 1000,
        "RAM overcommit: {}",
        live.reserved.ram_bytes
    );
    assert!(
        live.reserved.vram_bytes.get("gpu0").copied().unwrap_or(0) <= 500,
        "VRAM overcommit: {:?}",
        live.reserved.vram_bytes
    );
    assert!(
        live.reservations <= 10,
        "reservation count over budget: {}",
        live.reservations
    );
    for handle in handles {
        let snapshot = handle.join().unwrap();
        assert!(snapshot.reserved.ram_bytes <= 1000);
        assert!(snapshot.reservations <= 10);
    }
    let after = governor.snapshot().unwrap();
    assert_eq!(
        after.reserved.ram_bytes, 0,
        "dropped reservations must release"
    );
    assert_eq!(after.reservations, 0);
}

#[test]
fn release_is_idempotent_via_drop_and_repeat_reserve() {
    let governor = ResourceGovernor::new(Budget {
        ram_bytes: 200,
        vram_bytes: BTreeMap::new(),
    })
    .unwrap();
    {
        let _first = governor
            .reserve(Request {
                ram_bytes: 200,
                gpu: None,
            })
            .unwrap();
        assert!(governor
            .reserve(Request {
                ram_bytes: 1,
                gpu: None
            })
            .is_err());
    }
    let snapshot = governor.snapshot().unwrap();
    assert_eq!(snapshot.reserved.ram_bytes, 0);
    assert!(governor
        .reserve(Request {
            ram_bytes: 200,
            gpu: None
        })
        .is_ok());
}
