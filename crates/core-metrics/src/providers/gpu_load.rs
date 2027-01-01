// Copyright 2026 Tahsan Ahmed Rafat and contributors
// SPDX-License-Identifier: Apache-2.0

//! How busy the graphics cards are, from Windows itself, as its Task Manager
//! says it. For the history while nobody looks: NVIDIA's own library knows far
//! more, but takes some 18 MB for as long as it is loaded.

use std::time::{Duration, Instant};

use core_model::{GpuSnapshot, Metric};

use super::{GpuProvider, NoGpuProvider};

/// Asking one part takes the driver half a millisecond, and a card has many
/// that never do anything. One that did nothing for so many questions is asked
/// only now and then,
const AWAKE: u32 = 5;
/// so many of them each time, one after the other.
const IN_TURN: usize = 2;
/// Cards come and go.
const LOOK_AGAIN: Duration = Duration::from_secs(60);

/// One engine of one card: for drawing, copying, films and so on.
#[derive(Debug, Clone, PartialEq)]
struct Part {
    card: (u32, i32),
    number: u32,
    /// How long it has worked so far, in steps of 100 ns, when it was asked.
    worked: u64,
    at: Instant,
    /// For how many questions it has done nothing.
    still: u32,
}

/// The busiest part of the busiest card, between two questions.
pub struct GpuLoad {
    parts: Vec<Part>,
    /// Whose turn it is among the sleeping ones.
    turn: usize,
    listed: Instant,
}

impl GpuLoad {
    pub fn open() -> Option<Self> {
        let parts = all_parts();
        (!parts.is_empty()).then(|| Self {
            parts,
            turn: 0,
            listed: Instant::now(),
        })
    }

    /// In percent. `None`: a card came or went, so there is nothing to
    /// compare with yet.
    fn busiest(&mut self) -> Option<f32> {
        if self.listed.elapsed() > LOOK_AGAIN {
            self.listed = Instant::now();
            if cards().iter().map(|card| card.1 as usize).sum::<usize>() != self.parts.len() {
                self.parts = all_parts();
                return None;
            }
        }
        let asked = whose_turn(&self.parts, &mut self.turn);
        let mut most = 0f32;
        for index in asked {
            let part = &mut self.parts[index];
            let Some(now) = worked(part.card, part.number) else {
                // The card is gone.
                self.parts = all_parts();
                return None;
            };
            let busy = share(part.worked, now, part.at.elapsed());
            part.still = if now == part.worked {
                part.still.saturating_add(1)
            } else {
                0
            };
            (part.worked, part.at) = (now, Instant::now());
            most = most.max(busy);
        }
        Some(most)
    }
}

impl GpuProvider for GpuLoad {
    fn sample(&mut self) -> GpuSnapshot {
        let mut answer = NoGpuProvider::new("Only asked for while somebody looks").sample();
        if let Some(busy) = self.busiest() {
            answer.usage_percent = Metric::available(busy);
        }
        answer
    }
}

/// Those that work, and a few of the others.
fn whose_turn(parts: &[Part], turn: &mut usize) -> Vec<usize> {
    let (mut asked, still): (Vec<usize>, Vec<usize>) =
        (0..parts.len()).partition(|index| parts[*index].still < AWAKE);
    let few = IN_TURN.min(still.len());
    asked.extend((0..few).map(|step| still[(*turn + step) % still.len()]));
    *turn = turn.wrapping_add(few);
    asked
}

/// How much of the time that passed was work, in percent.
fn share(before: u64, now: u64, passed: Duration) -> f32 {
    let passed = passed.as_secs_f64() * 1e7;
    if passed <= 0.0 {
        return 0.0;
    }
    (now.saturating_sub(before) as f64 / passed * 100.0).min(100.0) as f32
}

fn all_parts() -> Vec<Part> {
    let mut parts = Vec::new();
    for (card, count) in cards() {
        for number in 0..count {
            if let Some(worked) = worked(card, number) {
                parts.push(Part {
                    card,
                    number,
                    worked,
                    at: Instant::now(),
                    // One that has never worked will hardly begin now.
                    still: if worked == 0 { AWAKE } else { 0 },
                });
            }
        }
    }
    parts
}

#[cfg(windows)]
mod imp {
    use windows::Wdk::Graphics::Direct3D::{
        D3DKMT_ADAPTERINFO, D3DKMT_CLOSEADAPTER, D3DKMT_ENUMADAPTERS2, D3DKMT_QUERYSTATISTICS,
        D3DKMT_QUERYSTATISTICS_0, D3DKMT_QUERYSTATISTICS_ADAPTER, D3DKMT_QUERYSTATISTICS_NODE,
        D3DKMT_QUERYSTATISTICS_QUERY_NODE, D3DKMTCloseAdapter, D3DKMTEnumAdapters2,
        D3DKMTQueryStatistics,
    };
    use windows::Win32::Foundation::LUID;

    fn answered(ask: &mut D3DKMT_QUERYSTATISTICS) -> bool {
        // The binding calls it a constant, but the answer is written into it.
        // SAFETY: a plain question with a struct that may be written to.
        unsafe { D3DKMTQueryStatistics(std::ptr::from_mut(ask).cast_const()) }.is_ok()
    }

    /// Every card with the number of its parts.
    pub fn cards() -> Vec<((u32, i32), u32)> {
        let mut all = [D3DKMT_ADAPTERINFO::default(); 16];
        let mut list = D3DKMT_ENUMADAPTERS2 {
            NumAdapters: all.len() as u32,
            pAdapters: all.as_mut_ptr(),
        };
        // SAFETY: the list is as long as Windows was told.
        if unsafe { D3DKMTEnumAdapters2(&mut list) }.is_err() {
            return Vec::new();
        }
        all.iter()
            .take(list.NumAdapters as usize)
            .map(|adapter| {
                let mut ask = D3DKMT_QUERYSTATISTICS {
                    Type: D3DKMT_QUERYSTATISTICS_ADAPTER,
                    AdapterLuid: adapter.AdapterLuid,
                    ..Default::default()
                };
                let parts = if answered(&mut ask) {
                    // SAFETY: this is what was asked for.
                    unsafe { ask.QueryResult.AdapterInformation.NodeCount }.min(64)
                } else {
                    0
                };
                // SAFETY: the list has opened it.
                let _ = unsafe {
                    D3DKMTCloseAdapter(&D3DKMT_CLOSEADAPTER {
                        hAdapter: adapter.hAdapter,
                    })
                };
                let id = adapter.AdapterLuid;
                ((id.LowPart, id.HighPart), parts)
            })
            .collect()
    }

    /// How long this part has worked so far.
    pub fn worked((low, high): (u32, i32), number: u32) -> Option<u64> {
        let mut ask = D3DKMT_QUERYSTATISTICS {
            Type: D3DKMT_QUERYSTATISTICS_NODE,
            AdapterLuid: LUID {
                LowPart: low,
                HighPart: high,
            },
            Anonymous: D3DKMT_QUERYSTATISTICS_0 {
                QueryNode: D3DKMT_QUERYSTATISTICS_QUERY_NODE { NodeId: number },
            },
            ..Default::default()
        };
        answered(&mut ask).then(|| {
            // SAFETY: this is what was asked for.
            let time = unsafe {
                ask.QueryResult
                    .NodeInformation
                    .GlobalInformation
                    .RunningTime
            };
            time.max(0) as u64
        })
    }
}

#[cfg(not(windows))]
mod imp {
    pub fn cards() -> Vec<((u32, i32), u32)> {
        Vec::new()
    }
    pub fn worked(_card: (u32, i32), _number: u32) -> Option<u64> {
        None
    }
}

use imp::{cards, worked};

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn work_is_a_share_of_the_time() {
        let second = Duration::from_secs(1);
        assert_eq!(share(0, 2_500_000, second), 25.0);
        assert_eq!(share(0, 30_000_000, second), 100.0);
        assert_eq!(share(0, 10_000_000, second * 4), 25.0, "asked later");
        // One that started anew.
        assert_eq!(share(500, 0, second), 0.0);
        assert_eq!(share(0, 5, Duration::ZERO), 0.0);
    }

    #[test]
    fn every_part_has_its_turn() {
        let part = |number, still| Part {
            card: (1, 0),
            number,
            worked: 0,
            at: Instant::now(),
            still,
        };
        let parts: Vec<Part> = (0..7)
            .map(|n| part(n, if n < 2 { 0 } else { AWAKE }))
            .collect();
        let mut turn = 0;
        let mut seen = std::collections::HashSet::new();
        for _ in 0..3 {
            let asked = whose_turn(&parts, &mut turn);
            assert!(asked.contains(&0) && asked.contains(&1), "they work");
            assert_eq!(asked.len(), 4);
            seen.extend(asked);
        }
        assert_eq!(seen.len(), 7);
        assert!(whose_turn(&[], &mut turn).is_empty());
    }

    #[cfg(windows)]
    #[test]
    fn windows_answers() {
        if let Some(mut load) = GpuLoad::open() {
            for _ in 0..20 {
                std::thread::sleep(Duration::from_millis(10));
                let busy = load.sample().usage_percent;
                assert!(busy.value().is_some_and(|v| (0.0..=100.0).contains(v)));
            }
        }
    }
}
