//! Short original effects synthesized locally. Audio failures must never block editing.
use std::{cell::RefCell, collections::HashMap, f32::consts::TAU};
use wasm_bindgen::JsValue;
use wasm_bindgen_futures::JsFuture;
use web_sys::{AudioBuffer, AudioContext, AudioContextState};

const RATE: usize = 24000;
const KEY: &str = "vault-editor.sound";

#[derive(Clone, Copy, Hash, PartialEq, Eq)]
pub enum Cue {
    Key,
    Select,
    Confirm,
    Error,
    Ready,
    Verified,
    Close,
}
use Cue::*;

// Each note has an offset, pitch, duration and amplitude. Combine a short
// mechanical impact with a slightly detuned electronic ring.
fn samples(cue: Cue) -> Vec<f32> {
    let notes: &[(usize, f32, usize, f32)] = match cue {
        Key => &[(0, 1240., 26, 0.042), (9, 330., 25, 0.030)],
        Select => &[(0, 740., 46, 0.052), (19, 1110., 40, 0.038)],
        Confirm => &[(0, 620., 64, 0.055), (52, 930., 75, 0.060)],
        Error => &[(0, 245., 92, 0.078), (100, 168., 122, 0.075)],
        Ready => &[
            (0, 390., 82, 0.045),
            (46, 780., 82, 0.060),
            (100, 1170., 138, 0.045),
        ],
        Verified => &[
            (0, 660., 88, 0.054),
            (66, 990., 78, 0.055),
            (125, 1320., 148, 0.045),
        ],
        Close => &[(0, 580., 65, 0.05), (49, 290., 93, 0.05)],
    };
    let ms = RATE / 1000;
    let length = notes
        .iter()
        .map(|(start, _, duration, _)| start + duration)
        .max()
        .unwrap_or_default();
    let mut pcm = vec![0.; length * ms];
    let mut seed = 0x9e3779b9_u32;
    for &(start, hz, duration, level) in notes {
        let len = duration * ms;
        for (i, sample) in pcm[start * ms..][..len].iter_mut().enumerate() {
            let t = i as f32 / RATE as f32;
            let phase = TAU * hz * t * (1.025 - 0.025 * (i as f32 / len as f32));
            let envelope = (t * 600.).min(1.) * (1. - i as f32 / len as f32).powi(2);
            seed = seed.wrapping_mul(1664525).wrapping_add(1013904223);
            let noise = (seed as i32 as f32 / i32::MAX as f32) * (-360. * t).exp();
            let impact = if cue == Key { 2.1 } else { 0.38 };
            let ring = phase.sin() + 0.26 * (phase * 3.01).sin() + 0.1 * (phase * 5.).sin();
            *sample += level * envelope * (ring + impact * noise);
        }
    }
    pcm
}

struct Player {
    enabled: bool,
    context: Option<AudioContext>,
    buffers: HashMap<Cue, AudioBuffer>,
    last_key: Option<f64>,
}

fn storage() -> Option<web_sys::Storage> {
    web_sys::window()?.local_storage().ok().flatten()
}

thread_local! {
    static PLAYER:RefCell<Player>=RefCell::new(Player{
        enabled:storage().and_then(|s|s.get_item(KEY).ok().flatten()).as_deref()!=Some("off"),
        context:None,buffers:HashMap::new(),last_key:None,
    });
}

fn ignore_failure(promise: js_sys::Promise) {
    wasm_bindgen_futures::spawn_local(async move {
        let _ = JsFuture::from(promise).await;
    });
}

impl Player {
    fn trigger(&mut self, cue: Cue) -> Result<(), JsValue> {
        if !self.enabled {
            return Ok(());
        }
        if self.context.is_none() {
            self.context = Some(AudioContext::new()?)
        }
        let Some(ctx) = &self.context else {
            return Ok(());
        };
        if ctx.state() == AudioContextState::Suspended {
            ignore_failure(ctx.resume()?);
        }
        if cue == Key {
            let now = ctx.current_time();
            if self.last_key.is_some_and(|last| now - last < 0.028) {
                return Ok(());
            }
            self.last_key = Some(now);
        }
        let buffer = match self.buffers.entry(cue) {
            std::collections::hash_map::Entry::Occupied(e) => e.into_mut(),
            std::collections::hash_map::Entry::Vacant(e) => {
                let data = samples(cue);
                let buffer = ctx.create_buffer(1, data.len() as u32, RATE as f32)?;
                buffer.copy_to_channel(&data, 0)?;
                e.insert(buffer)
            }
        };
        let source = ctx.create_buffer_source()?;
        source.set_buffer(Some(buffer));
        if cue == Key {
            source
                .playback_rate()
                .set_value(0.92 + js_sys::Math::random() as f32 * 0.16)
        }
        source.connect_with_audio_node(&ctx.destination())?;
        source.start()
    }
}

pub fn play(cue: Cue) {
    PLAYER.with_borrow_mut(|p| {
        let _ = p.trigger(cue);
    });
}

pub fn enabled() -> bool {
    PLAYER.with_borrow(|p| p.enabled)
}

pub fn toggle() -> bool {
    PLAYER.with_borrow_mut(|p| {
        p.enabled = !p.enabled;
        if let Some(store) = storage() {
            let _ = store.set_item(KEY, if p.enabled { "on" } else { "off" });
        }
        if p.enabled {
            let _ = p.trigger(Confirm);
        } else {
            if let Some(ctx) = p.context.take()
                && let Ok(done) = ctx.close()
            {
                ignore_failure(done)
            }
            p.buffers.clear();
            p.last_key = None;
        }
        p.enabled
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn short_effects_are_audible_bounded_and_fade_out() {
        for cue in [Key, Select, Confirm, Error, Ready, Verified, Close] {
            let pcm = samples(cue);
            assert!(pcm.len() < RATE / 3);
            assert!(pcm.iter().all(|v| v.abs() < 0.2));
            assert!(pcm.iter().any(|v| v.abs() > 0.02));
            assert_eq!(pcm[0], 0.);
            assert!(pcm.last().unwrap().abs() < 0.0001);
        }
    }
}
