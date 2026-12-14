use crate::ui::WaveType;
use nice_plug::editor::dpi::LogicalSize;
use nice_plug::{
    prelude::*,
    util::{db_to_gain_fast, midi_key_to_freq},
};
use nice_plug_iced::iced::{PollSubNotifier, Theme};
use nice_plug_iced::{
    IcedEditor, IcedEditorState, IcedNiceSettings, application, create_iced_editor,
};
use std::sync::RwLock;
use std::sync::atomic::Ordering;
use std::{f32::consts, sync::Arc};

mod ui;

const MIN_SIZE: LogicalSize<f32> = LogicalSize::new(300.0, 400.0);
const RESIZE_HINT: ResizeHint = ResizeHint::resizable().with_min_logical_size(MIN_SIZE);

pub struct MainPlugin {
    params: Arc<PluginParams>,
    editor_state: Arc<IcedEditorState>,
    shared_state: SharedState,
    notifier: PollSubNotifier,
    sample_rate: f32,
    midi_keys: Box<[(f32, f32, f32)]>, // key - (frequency, gain, phase)
}

#[derive(Debug, Params)]
struct PluginParams {}

struct SharedState {
    pub gain: Arc<AtomicF32>,
    pub duty_cycle: Arc<AtomicF32>,
    pub wave_type: Arc<RwLock<WaveType>>,
}
impl SharedState {
    pub fn new() -> Self {
        Self {
            gain: Arc::new(AtomicF32::new(0.0)),
            duty_cycle: Arc::new(AtomicF32::new(0.5)),
            wave_type: Arc::new(RwLock::new(WaveType::Sine)),
        }
    }
}

impl Default for MainPlugin {
    fn default() -> Self {
        Self {
            params: Arc::new(PluginParams {}),
            shared_state: SharedState::new(),
            editor_state: IcedEditorState::from_size(LogicalSize::new(800, 600), 1.0),
            notifier: PollSubNotifier::new(),
            sample_rate: 1.0,
            midi_keys: Box::from([Default::default(); 256]),
        }
    }
}

impl MainPlugin {
    fn calculate_sine(&mut self) -> f32 {
        let mut wave = 0.0;
        for (freq, gain, phase) in self.midi_keys.iter_mut() {
            if *gain == 0.0 {
                continue;
            }
            wave += (*phase * consts::TAU).sin() * *gain;
            *phase = (*phase + *freq / self.sample_rate) % 1.0;
        }
        wave
    }
    fn calculate_pulse(&mut self, duty_cycle: f32) -> f32 {
        let mut wave = 0.0;
        for (freq, gain, phase) in self.midi_keys.iter_mut() {
            if *gain == 0.0 {
                continue;
            }
            wave += if *phase <= duty_cycle { 1.0 } else { -1.0 } * *gain;
            *phase = (*phase + *freq / self.sample_rate) % 1.0;
        }
        wave
    }
    fn calculate_triangle(&mut self, duty_cycle: f32) -> f32 {
        let mut wave = 0.0;
        for (freq, gain, phase) in self.midi_keys.iter_mut() {
            if *gain == 0.0 {
                continue;
            }
            wave += (if *phase <= duty_cycle {
                *phase / duty_cycle
            } else {
                (1.0 - *phase) / (1.0 - duty_cycle)
            } * 2.0
                - 1.0)
                * *gain;
            *phase = (*phase + *freq / self.sample_rate) % 1.0;
        }
        wave
    }
}

impl Plugin for MainPlugin {
    const NAME: &'static str = "Synthoza";
    const VENDOR: &'static str = "molor824";
    const URL: &'static str = "https://github.com/molor824/Synthoza";
    const EMAIL: &'static str = "info@example.com";
    const VERSION: &'static str = env!("CARGO_PKG_VERSION");

    const AUDIO_IO_LAYOUTS: &'static [AudioIOLayout] = &[
        AudioIOLayout {
            main_input_channels: NonZeroU32::new(2),
            main_output_channels: NonZeroU32::new(2),
            ..AudioIOLayout::const_default()
        },
        AudioIOLayout {
            main_input_channels: NonZeroU32::new(1),
            main_output_channels: NonZeroU32::new(1),
            ..AudioIOLayout::const_default()
        },
    ];

    const MIDI_INPUT: MidiConfig = MidiConfig::Basic;
    const SAMPLE_ACCURATE_AUTOMATION: bool = true;

    type Editor = IcedEditor;
    type SysExMessage = ();
    type BackgroundTask = ();

    fn activate(
        &mut self,
        _audio_io_layout: &AudioIOLayout,
        buffer_config: &BufferConfig,
        _context: &mut impl ActivateContext<Self>,
    ) -> bool {
        self.sample_rate = buffer_config.sample_rate;
        true
    }

    fn params(&self) -> Arc<dyn Params> {
        self.params.clone()
    }

    fn reset(&mut self) {
        for tuple in self.midi_keys.iter_mut() {
            *tuple = Default::default();
        }
    }

    fn editor(&mut self, _async_executor: AsyncExecutor<Self>) -> Option<Self::Editor> {
        create_iced_editor(
            self.editor_state.clone(),
            ui::PState::new(&self.shared_state),
            self.notifier.clone(),
            IcedNiceSettings::new().with_resize_hint(RESIZE_HINT),
            |editor_state, nice_ctx| {
                Ok(application(
                    editor_state,
                    nice_ctx,
                    ui::Ui::new,
                    ui::Ui::update,
                    ui::Ui::view,
                )
                .theme(|_: &ui::Ui| Some(Theme::Dark))
                .run())
            },
        )
    }

    fn process(
        &mut self,
        buffer: &mut Buffer,
        _aux: &mut AuxiliaryBuffers,
        context: &mut impl ProcessContext<Self>,
    ) -> ProcessStatus {
        let mut next_event = context.next_event();

        for (sample_id, channel_samples) in buffer.iter_samples().enumerate() {
            while let Some(event) = next_event {
                if event.timing() > sample_id as u32 {
                    break;
                }

                match event {
                    NoteEvent::NoteOn { key, velocity, .. } => {
                        let key = key.number_or_middle_c();
                        self.midi_keys[key as usize] = (midi_key_to_freq(key), velocity, 0.0);
                    }
                    NoteEvent::NoteOff { key, .. } => {
                        self.midi_keys[key.number_or_middle_c() as usize] = Default::default();
                    }
                    NoteEvent::PolyPressure { key, pressure, .. } => {
                        self.midi_keys[key.number_or_middle_c() as usize].1 = pressure;
                    }
                    _ => {}
                }
                next_event = context.next_event();
            }

            let gain = self.shared_state.gain.load(Ordering::Relaxed);
            let duty_cycle = self.shared_state.duty_cycle.load(Ordering::Relaxed);
            let wave_type = *self.shared_state.wave_type.read().unwrap();
            let wave = match wave_type {
                WaveType::Sine => self.calculate_sine(),
                WaveType::Triangle => self.calculate_triangle(duty_cycle),
                WaveType::Pulse => self.calculate_pulse(duty_cycle),
            } * db_to_gain_fast(gain);

            for sample in channel_samples {
                *sample = wave;
            }
        }

        ProcessStatus::KeepAlive
    }

    fn deactivate(&mut self) {}
}

impl ClapPlugin for MainPlugin {
    const CLAP_ID: &'static str = "Synthoza";
    const CLAP_DESCRIPTION: Option<&'static str> = Some("Make music via programming.");
    const CLAP_MANUAL_URL: Option<&'static str> = Some(Self::URL);
    const CLAP_SUPPORT_URL: Option<&'static str> = None;
    const CLAP_FEATURES: &'static [ClapFeature] = &[
        ClapFeature::Instrument,
        ClapFeature::Synthesizer,
        ClapFeature::Stereo,
    ];
}

impl Vst3Plugin for MainPlugin {
    const VST3_CLASS_ID: [u8; 16] = *b"Synthoza\0\0\0\0\0\0\0\0";
    const VST3_SUBCATEGORIES: &'static [Vst3SubCategory] = &[Vst3SubCategory::Fx];
}

nice_export_clap!(MainPlugin);
nice_export_vst3!(MainPlugin);
