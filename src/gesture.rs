// Times are passed in rather than read from the clock so the tests can fake them.

use std::time::{Duration, Instant};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Gesture {
    Taps(u8),
    // repeat is false the first time a hold fires, true for the auto-repeats after
    Hold { taps_before: u8, repeat: bool },
}

#[derive(Debug, Clone, Copy)]
pub struct Timing {
    pub hold: Duration,
    pub tap_gap: Duration,
    pub repeat: Duration,
}

#[derive(Debug, Clone, Copy)]
enum State {
    Idle,
    Pressed { since: Instant, taps_before: u8 },
    Released { since: Instant, taps: u8 },
    Holding { taps_before: u8, next: Instant },
}

pub struct Detector {
    timing: Timing,
    state: State,
}

impl Detector {
    pub fn new(timing: Timing) -> Self {
        Self {
            timing,
            state: State::Idle,
        }
    }

    pub fn is_idle(&self) -> bool {
        matches!(self.state, State::Idle)
    }

    pub fn key_down(&mut self, t: Instant) -> Option<Gesture> {
        self.state = match self.state {
            State::Idle => State::Pressed {
                since: t,
                taps_before: 0,
            },
            State::Released { taps, .. } => State::Pressed {
                since: t,
                taps_before: taps,
            },
            // already down, this is just Windows key repeat
            s => s,
        };
        None
    }

    pub fn key_up(&mut self, t: Instant) -> Option<Gesture> {
        match self.state {
            State::Pressed { since, taps_before } => {
                if t.saturating_duration_since(since) >= self.timing.hold {
                    // held long enough but no tick caught it, still a hold
                    self.state = State::Idle;
                    return Some(Gesture::Hold {
                        taps_before,
                        repeat: false,
                    });
                }
                let taps = taps_before + 1;
                // nothing goes past triple, so no point waiting for another tap
                if taps >= 3 {
                    self.state = State::Idle;
                    Some(Gesture::Taps(taps))
                } else {
                    self.state = State::Released { since: t, taps };
                    None
                }
            }
            State::Holding { .. } => {
                self.state = State::Idle;
                None
            }
            _ => None,
        }
    }

    pub fn tick(&mut self, now: Instant) -> Option<Gesture> {
        match self.state {
            State::Pressed { since, taps_before }
                if now.saturating_duration_since(since) >= self.timing.hold =>
            {
                self.state = State::Holding {
                    taps_before,
                    next: now + self.timing.repeat,
                };
                Some(Gesture::Hold {
                    taps_before,
                    repeat: false,
                })
            }
            State::Released { since, taps }
                if now.saturating_duration_since(since) >= self.timing.tap_gap =>
            {
                self.state = State::Idle;
                Some(Gesture::Taps(taps))
            }
            State::Holding { taps_before, next } if now >= next => {
                self.state = State::Holding {
                    taps_before,
                    next: now + self.timing.repeat,
                };
                Some(Gesture::Hold {
                    taps_before,
                    repeat: true,
                })
            }
            _ => None,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn det() -> (Detector, Instant) {
        let timing = Timing {
            hold: Duration::from_millis(300),
            tap_gap: Duration::from_millis(250),
            repeat: Duration::from_millis(100),
        };
        (Detector::new(timing), Instant::now())
    }

    fn ms(base: Instant, n: u64) -> Instant {
        base + Duration::from_millis(n)
    }

    #[test]
    fn single_tap() {
        let (mut d, t) = det();
        d.key_down(ms(t, 0));
        assert_eq!(d.key_up(ms(t, 80)), None);
        assert_eq!(d.tick(ms(t, 200)), None);
        assert_eq!(d.tick(ms(t, 330)), Some(Gesture::Taps(1)));
        assert!(d.is_idle());
    }

    #[test]
    fn double_tap() {
        let (mut d, t) = det();
        d.key_down(ms(t, 0));
        d.key_up(ms(t, 80));
        assert_eq!(d.tick(ms(t, 150)), None);
        d.key_down(ms(t, 160));
        d.key_up(ms(t, 240));
        assert_eq!(d.tick(ms(t, 400)), None);
        assert_eq!(d.tick(ms(t, 500)), Some(Gesture::Taps(2)));
    }

    #[test]
    fn triple_tap_fires_immediately() {
        let (mut d, t) = det();
        for i in 0..2 {
            d.key_down(ms(t, i * 150));
            d.key_up(ms(t, i * 150 + 60));
        }
        d.key_down(ms(t, 300));
        assert_eq!(d.key_up(ms(t, 360)), Some(Gesture::Taps(3)));
        assert!(d.is_idle());
    }

    #[test]
    fn hold_repeats_until_release() {
        let (mut d, t) = det();
        d.key_down(ms(t, 0));
        d.key_down(ms(t, 30)); // OS auto-repeat ignored
        assert_eq!(d.tick(ms(t, 200)), None);
        assert_eq!(
            d.tick(ms(t, 300)),
            Some(Gesture::Hold {
                taps_before: 0,
                repeat: false
            })
        );
        assert_eq!(d.tick(ms(t, 350)), None);
        assert_eq!(
            d.tick(ms(t, 400)),
            Some(Gesture::Hold {
                taps_before: 0,
                repeat: true
            })
        );
        assert_eq!(d.key_up(ms(t, 450)), None);
        assert!(d.is_idle());
        assert_eq!(d.tick(ms(t, 1000)), None);
    }

    #[test]
    fn tap_then_hold() {
        let (mut d, t) = det();
        d.key_down(ms(t, 0));
        d.key_up(ms(t, 80));
        d.key_down(ms(t, 180));
        assert_eq!(
            d.tick(ms(t, 480)),
            Some(Gesture::Hold {
                taps_before: 1,
                repeat: false
            })
        );
        d.key_up(ms(t, 600));
        assert!(d.is_idle());
    }

    #[test]
    fn long_press_without_tick_is_hold() {
        let (mut d, t) = det();
        d.key_down(ms(t, 0));
        assert_eq!(
            d.key_up(ms(t, 500)),
            Some(Gesture::Hold {
                taps_before: 0,
                repeat: false
            })
        );
    }
}
