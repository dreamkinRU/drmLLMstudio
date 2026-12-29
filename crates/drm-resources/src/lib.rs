//! Atomic logical reservation governor. Not an OS-enforced RAM/VRAM cap.
#![forbid(unsafe_code)]
use std::collections::BTreeMap;
use std::sync::{Arc, Mutex};

const MAX_DEVICES: usize = 16;
const MAX_RESERVATIONS: usize = 256;

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Budget {
    pub ram_bytes: u64,
    pub vram_bytes: BTreeMap<String, u64>,
}
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Request {
    pub ram_bytes: u64,
    pub gpu: Option<(String, u64)>,
}
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Snapshot {
    pub limits: Budget,
    pub reserved: Budget,
    pub reservations: usize,
}
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum ResourceError {
    Invalid,
    UnknownGpu,
    Insufficient,
    Capacity,
    Poisoned,
}

struct State {
    limits: Budget,
    reservations: BTreeMap<u64, Request>,
    next: u64,
}

fn valid_budget(budget: &Budget) -> bool {
    budget.vram_bytes.len() <= MAX_DEVICES
        && budget
            .vram_bytes
            .keys()
            .all(|id| !id.is_empty() && id.len() <= 128)
}

impl State {
    fn used(&self) -> Result<Budget, ResourceError> {
        let mut used = Budget {
            ram_bytes: 0,
            vram_bytes: BTreeMap::new(),
        };
        for request in self.reservations.values() {
            used.ram_bytes = used
                .ram_bytes
                .checked_add(request.ram_bytes)
                .ok_or(ResourceError::Capacity)?;
            if let Some((gpu, bytes)) = &request.gpu {
                let amount = used.vram_bytes.entry(gpu.clone()).or_default();
                *amount = amount.checked_add(*bytes).ok_or(ResourceError::Capacity)?;
            }
        }
        Ok(used)
    }
}

/// One governor per composition root; handles share a single mutex.
pub struct ResourceGovernor {
    state: Arc<Mutex<State>>,
}

/// Non-cloneable RAII reservation. Release exactly once on drop.
pub struct Reservation {
    state: Arc<Mutex<State>>,
    id: u64,
}

impl ResourceGovernor {
    pub fn new(limits: Budget) -> Result<Self, ResourceError> {
        if !valid_budget(&limits) {
            return Err(ResourceError::Invalid);
        }
        Ok(Self {
            state: Arc::new(Mutex::new(State {
                limits,
                reservations: BTreeMap::new(),
                next: 0,
            })),
        })
    }
    pub fn reserve(&self, request: Request) -> Result<Reservation, ResourceError> {
        if request.ram_bytes == 0 && request.gpu.is_none() {
            return Err(ResourceError::Invalid);
        }
        if request
            .gpu
            .as_ref()
            .is_some_and(|(gpu, bytes)| gpu.is_empty() || gpu.len() > 128 || *bytes == 0)
        {
            return Err(ResourceError::Invalid);
        }
        let mut state = self.state.lock().map_err(|_| ResourceError::Poisoned)?;
        if state.reservations.len() >= MAX_RESERVATIONS {
            return Err(ResourceError::Capacity);
        }
        let used = state.used()?;
        // A reduced limit may be below current usage. Never evict foreign processes.
        if used
            .ram_bytes
            .checked_add(request.ram_bytes)
            .ok_or(ResourceError::Capacity)?
            > state.limits.ram_bytes
        {
            return Err(ResourceError::Insufficient);
        }
        for (gpu, bytes) in &used.vram_bytes {
            if *bytes > state.limits.vram_bytes.get(gpu).copied().unwrap_or(0) {
                return Err(ResourceError::Insufficient);
            }
        }
        if let Some((gpu, bytes)) = &request.gpu {
            let limit = state
                .limits
                .vram_bytes
                .get(gpu)
                .ok_or(ResourceError::UnknownGpu)?;
            let sum = used
                .vram_bytes
                .get(gpu)
                .copied()
                .unwrap_or(0)
                .checked_add(*bytes)
                .ok_or(ResourceError::Capacity)?;
            if sum > *limit {
                return Err(ResourceError::Insufficient);
            }
        }
        state.next = state.next.checked_add(1).ok_or(ResourceError::Capacity)?;
        let id = state.next;
        state.reservations.insert(id, request);
        Ok(Reservation {
            state: Arc::clone(&self.state),
            id,
        })
    }
    pub fn set_limits(&self, limits: Budget) -> Result<(), ResourceError> {
        if !valid_budget(&limits) {
            return Err(ResourceError::Invalid);
        }
        self.state
            .lock()
            .map_err(|_| ResourceError::Poisoned)?
            .limits = limits;
        Ok(())
    }
    pub fn snapshot(&self) -> Result<Snapshot, ResourceError> {
        let state = self.state.lock().map_err(|_| ResourceError::Poisoned)?;
        Ok(Snapshot {
            limits: state.limits.clone(),
            reserved: state.used()?,
            reservations: state.reservations.len(),
        })
    }
}
impl Reservation {
    pub const fn id(&self) -> u64 {
        self.id
    }
    pub fn release(self) {} // Drop releases the unique handle.
}
impl Drop for Reservation {
    fn drop(&mut self) {
        // Remove only this handle. A poisoned governor remains closed to new admission.
        let mut state = self.state.lock().unwrap_or_else(|e| e.into_inner());
        state.reservations.remove(&self.id);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    fn governor() -> ResourceGovernor {
        ResourceGovernor::new(Budget {
            ram_bytes: 100,
            vram_bytes: BTreeMap::from([("g".into(), 50)]),
        })
        .unwrap()
    }
    #[test]
    fn atomic_ram_and_gpu_admission() {
        let g = governor();
        let a = g
            .reserve(Request {
                ram_bytes: 40,
                gpu: Some(("g".into(), 40)),
            })
            .unwrap();
        assert!(matches!(
            g.reserve(Request {
                ram_bytes: 20,
                gpu: Some(("g".into(), 20))
            }),
            Err(ResourceError::Insufficient)
        ));
        assert_eq!(g.snapshot().unwrap().reserved.ram_bytes, 40);
        drop(a);
        assert_eq!(g.snapshot().unwrap().reservations, 0);
    }
    #[test]
    fn unknown_gpu_is_not_zero_capacity() {
        assert!(matches!(
            governor().reserve(Request {
                ram_bytes: 1,
                gpu: Some(("unknown".into(), 1))
            }),
            Err(ResourceError::UnknownGpu)
        ));
    }
    #[test]
    fn lowered_limit_blocks_new_reservations() {
        let g = governor();
        let a = g
            .reserve(Request {
                ram_bytes: 80,
                gpu: None,
            })
            .unwrap();
        g.set_limits(Budget {
            ram_bytes: 50,
            vram_bytes: BTreeMap::new(),
        })
        .unwrap();
        assert!(matches!(
            g.reserve(Request {
                ram_bytes: 1,
                gpu: None
            }),
            Err(ResourceError::Insufficient)
        ));
        a.release();
        assert!(g
            .reserve(Request {
                ram_bytes: 1,
                gpu: None
            })
            .is_ok());
    }
    #[test]
    fn concurrent_admission_cannot_overbook() {
        let g = Arc::new(governor());
        let barrier = Arc::new(std::sync::Barrier::new(8));
        let threads: Vec<_> = (0..8)
            .map(|_| {
                let g = g.clone();
                let b = barrier.clone();
                std::thread::spawn(move || {
                    let held = g.reserve(Request {
                        ram_bytes: 30,
                        gpu: None,
                    });
                    b.wait();
                    held.is_ok()
                })
            })
            .collect();
        let accepted = threads
            .into_iter()
            .map(|t| t.join().unwrap())
            .filter(|v| *v)
            .count();
        assert_eq!(accepted, 3);
        assert_eq!(g.snapshot().unwrap().reservations, 0);
    }
}

pub mod placement;
pub mod telemetry;
