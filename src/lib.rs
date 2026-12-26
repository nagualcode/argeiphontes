//! Argeïphontes Lyre — Unified modern real-time Rust recreation of Akira Rabelais's
//! classic Mac OS Argeïphontes Lyre 1 & 2 electroacoustic processors, by Jardim Sonoro.

pub mod denormals;
pub mod dsp;
pub mod params;
pub mod presets;
pub mod ui;

#[cfg(test)]
mod tests;

use std::sync::Arc;
use truce::prelude::*;

use crate::denormals::NoDenormals;
use crate::dsp::ArgeiphontesEngine;
use crate::params::ArgeiphontesParams;

const CHUNK_SIZE: usize = 512;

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

impl ArgeiphontesLyre {
    /// 8-voice DyFM, LQ operator keys, Sustain, Pitch Bend, All Sound Off, All Notes Off.
    #[inline]
    fn dispatch(&mut self, event: &EventBody, params: &ArgeiphontesParams) {
        match *event {
            EventBody::NoteOn { note, velocity, .. } if velocity > 0 => {
                self.engine.handle_note_on(note, velocity as f32 / 127.0, params);
            }
            EventBody::NoteOn { note, .. } | EventBody::NoteOff { note, .. } => self.engine.handle_note_off(note),
            EventBody::PitchBend { value, .. } => self.engine.handle_pitch_bend(value),
            EventBody::ControlChange { cc: 64, value, .. } => self.engine.handle_sustain(value >= 64),
            EventBody::ControlChange { cc: 120, .. } => self.engine.panic(),
            EventBody::ControlChange { cc: 123, .. } => self.engine.handle_all_notes_off(),
            _ => {}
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

        let total = buffer.num_samples();
        let channels = buffer.channels();
        let mut offset = if channels == 0 { total } else { 0 };
        let mut events = events.iter().peekable();

        while offset < total {
            // Notes start on the sample they were played, not at the top of the buffer
            while let Some(ev) = events.next_if(|ev| ev.sample_offset as usize <= offset) {
                state.dispatch(&ev.body, params);
            }
            let next_event = events.peek().map_or(total, |ev| (ev.sample_offset as usize).min(total));
            let chunk = (next_event - offset).min(CHUNK_SIZE);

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
                Some(&params.shared),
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
        for ev in events {
            state.dispatch(&ev.body, params);
        }

        ProcessStatus::Normal
    }

    fn tail(state: &Self::DspState) -> u32 {
        state.engine.tail_samples()
    }

    fn editor(params: Arc<ArgeiphontesParams>) -> Box<dyn Editor> {
        ui::create_editor(params)
    }
}

truce::plugin! {
    logic: ArgeiphontesLyre,
    params: ArgeiphontesParams,
}

truce::enable_rt_paranoid!();
