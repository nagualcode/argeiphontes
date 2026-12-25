//! Argeïphontes Lyre — Unified modern real-time Rust recreation of Akira Rabelais's
//! classic Mac OS Argeïphontes Lyre 1 & 2 electroacoustic processors, by Jardim Sonoro.

pub mod denormals;
pub mod dsp;
pub mod params;
pub mod presets;
pub mod ui;

#[cfg(test)]
mod tests;

use std::sync::{Arc, OnceLock};
use truce::prelude::*;

use crate::denormals::NoDenormals;
use crate::dsp::{ArgeiphontesEngine, UiTelemetry};
use crate::params::ArgeiphontesParams;

const CHUNK_SIZE: usize = 512;

pub fn shared_telemetry() -> &'static Arc<UiTelemetry> {
    static TELEMETRY: OnceLock<Arc<UiTelemetry>> = OnceLock::new();
    TELEMETRY.get_or_init(|| Arc::new(UiTelemetry::new()))
}

pub struct ArgeiphontesLyre {
    pub engine: ArgeiphontesEngine,
    in_l: [f32; CHUNK_SIZE],
    in_r: [f32; CHUNK_SIZE],
    out_l: [f32; CHUNK_SIZE],
    out_r: [f32; CHUNK_SIZE],
}

impl Default for ArgeiphontesLyre {
    fn default() -> Self {
        Self {
            engine: ArgeiphontesEngine::new(),
            in_l: [0.0; CHUNK_SIZE],
            in_r: [0.0; CHUNK_SIZE],
            out_l: [0.0; CHUNK_SIZE],
            out_r: [0.0; CHUNK_SIZE],
        }
    }
}

impl PluginLogic for ArgeiphontesLyre {
    type Params = ArgeiphontesParams;
    type DspState = Self;

    fn reset(state: &mut Self::DspState, _params: &Self::Params, config: &AudioConfig) {
        state.engine.set_sample_rate(config.sample_rate as f32);
        state.engine.reset();
    }

    fn process(
        state: &mut Self::DspState,
        params: &Self::Params,
        buffer: &mut AudioBuffer,
        events: &EventList,
        _context: &mut ProcessContext,
    ) -> ProcessStatus {
        let _guard = NoDenormals::new();

        // Dispatch incoming MIDI events (8-voice DyFM, LQ operator triggers, Sustain, PitchBend, CC 120 Panic)
        for ev in events.iter() {
            match ev.body {
                EventBody::NoteOn { note, velocity, .. } => {
                    if velocity > 0 {
                        state.engine.handle_note_on(note, velocity as f32 / 127.0, params);
                    } else {
                        state.engine.handle_note_off(note);
                    }
                }
                EventBody::NoteOff { note, .. } => state.engine.handle_note_off(note),
                EventBody::PitchBend { value, .. } => state.engine.handle_pitch_bend(value),
                EventBody::ControlChange { cc: 64, value, .. } => {
                    state.engine.handle_sustain(value >= 64);
                }
                EventBody::ControlChange { cc: 120, .. } => {
                    // MIDI CC 120: All Sound Off -> instant Panic
                    state.engine.trigger_midi_panic();
                }
                EventBody::ControlChange { cc: 123, .. } => {
                    // MIDI CC 123: All Notes Off
                    state.engine.handle_all_notes_off();
                }
                _ => {}
            }
        }

        let total = buffer.num_samples();
        let channels = buffer.channels();
        if total == 0 || channels == 0 {
            return ProcessStatus::Normal;
        }

        let telemetry = shared_telemetry();
        let mut offset = 0;

        while offset < total {
            let chunk = (total - offset).min(CHUNK_SIZE);

            {
                let (in0, _) = buffer.io(0);
                state.in_l[..chunk].copy_from_slice(&in0[offset..offset + chunk]);
            }
            if channels >= 2 {
                let (in1, _) = buffer.io(1);
                state.in_r[..chunk].copy_from_slice(&in1[offset..offset + chunk]);
            } else {
                state.in_r[..chunk].copy_from_slice(&state.in_l[..chunk]);
            }

            state.engine.process_block(
                &state.in_l[..chunk],
                &state.in_r[..chunk],
                &mut state.out_l[..chunk],
                &mut state.out_r[..chunk],
                params,
                Some(telemetry),
            );

            {
                let (_, out0) = buffer.io(0);
                out0[offset..offset + chunk].copy_from_slice(&state.out_l[..chunk]);
            }
            if channels >= 2 {
                let (_, out1) = buffer.io(1);
                out1[offset..offset + chunk].copy_from_slice(&state.out_r[..chunk]);
            }

            offset += chunk;
        }

        ProcessStatus::Normal
    }

    fn editor(params: Arc<ArgeiphontesParams>) -> Box<dyn Editor> {
        ui::create_editor(params, Arc::clone(shared_telemetry()))
    }
}

truce::plugin! {
    logic: ArgeiphontesLyre,
    params: ArgeiphontesParams,
}

truce::enable_rt_paranoid!();
